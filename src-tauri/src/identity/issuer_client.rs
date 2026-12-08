//! The organization's token service: OIDC identity + this machine's public key
//! in, one Setu JWT out.

use serde_json::json;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum IssuerError {
    IssuerRejected,
}

/// POST exactly `{oidc_id_token, oidc_access_token, public_key}` and return
/// the Setu JWT. Any non-200, malformed body or missing token is rejected.
pub async fn exchange(
    http: &reqwest::Client,
    url: &str,
    id_token: &str,
    access_token: Option<&str>,
    public_key: &str,
) -> Result<String, IssuerError> {
    let body = json!({
        "oidc_id_token": id_token,
        "oidc_access_token": access_token.unwrap_or(""),
        "public_key": public_key,
    });
    let response = http
        .post(url)
        .json(&body)
        .send()
        .await
        .map_err(|_| IssuerError::IssuerRejected)?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(IssuerError::IssuerRejected);
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|_| IssuerError::IssuerRejected)?;
    if bytes.len() > crate::identity::MAX_BODY_BYTES {
        return Err(IssuerError::IssuerRejected);
    }
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| IssuerError::IssuerRejected)?;
    value
        .get("token")
        .and_then(serde_json::Value::as_str)
        .filter(|token| !token.is_empty())
        .map(str::to_owned)
        .ok_or(IssuerError::IssuerRejected)
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    use super::*;

    async fn read_request(stream: &mut TcpStream) -> String {
        let mut bytes = Vec::new();
        let mut buffer = [0u8; 1024];
        loop {
            let read = stream.read(&mut buffer).await.expect("read");
            if read == 0 {
                break;
            }
            bytes.extend_from_slice(&buffer[..read]);
            if let Some(end) = bytes
                .windows(4)
                .position(|window| window == b"\r\n\r\n")
                .map(|index| index + 4)
            {
                let text = String::from_utf8_lossy(&bytes[..end]).into_owned();
                let length = text
                    .lines()
                    .find_map(|line| {
                        let (name, value) = line.split_once(':')?;
                        name.eq_ignore_ascii_case("content-length")
                            .then(|| value.trim().parse::<usize>().ok())
                            .flatten()
                    })
                    .unwrap_or(0);
                while bytes.len() < end + length {
                    let read = stream.read(&mut buffer).await.expect("body");
                    if read == 0 {
                        break;
                    }
                    bytes.extend_from_slice(&buffer[..read]);
                }
                return String::from_utf8_lossy(&bytes).into_owned();
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }

    async fn respond(stream: &mut TcpStream, status: &str, headers: &str, body: &str) {
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).await.expect("write");
        stream.shutdown().await.ok();
    }

    async fn one_shot(
        status: &'static str,
        headers: impl Into<String>,
        body: &'static str,
    ) -> (std::net::SocketAddr, tokio::sync::oneshot::Receiver<String>) {
        let headers = headers.into();
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.expect("accept");
            let request = read_request(&mut stream).await;
            let _ = tx.send(request);
            respond(&mut stream, status, &headers, body).await;
        });
        (addr, rx)
    }

    #[tokio::test]
    async fn the_exchange_posts_exactly_three_fields_and_returns_the_token() {
        let (addr, request) = one_shot("200 OK", "", r#"{"token":"SETU-JWT"}"#).await;
        let http = crate::identity::http_client().expect("client");
        let token = exchange(
            &http,
            &format!("http://{addr}/v1/identity"),
            "OIDC-ID",
            Some("OIDC-ACCESS"),
            "PUBLIC-KEY",
        )
        .await
        .expect("token");
        assert_eq!(token, "SETU-JWT");

        let request = request.await.expect("request");
        assert!(request.starts_with("POST /v1/identity HTTP/1.1"));
        let body = request.split("\r\n\r\n").nth(1).expect("body");
        let value: serde_json::Value = serde_json::from_str(body).expect("json body");
        assert_eq!(value["oidc_id_token"], "OIDC-ID");
        assert_eq!(value["oidc_access_token"], "OIDC-ACCESS");
        assert_eq!(value["public_key"], "PUBLIC-KEY");
        assert_eq!(value.as_object().expect("object").len(), 3);
    }

    #[tokio::test]
    async fn a_missing_access_token_is_sent_as_an_empty_string() {
        let (addr, request) = one_shot("200 OK", "", r#"{"token":"T"}"#).await;
        let http = crate::identity::http_client().expect("client");
        exchange(
            &http,
            &format!("http://{addr}/v1/identity"),
            "ID",
            None,
            "KEY",
        )
        .await
        .expect("token");
        let request = request.await.expect("request");
        let body = request.split("\r\n\r\n").nth(1).expect("body");
        let value: serde_json::Value = serde_json::from_str(body).expect("json body");
        assert_eq!(value["oidc_access_token"], "");
    }

    #[tokio::test]
    async fn non_200_malformed_and_missing_tokens_are_issuer_rejected() {
        let http = crate::identity::http_client().expect("client");
        for (status, body) in [
            ("400 Bad Request", r#"{"token":"T"}"#),
            ("500 Internal Server Error", r#"{"token":"T"}"#),
            ("200 OK", "not json"),
            ("200 OK", r#"{}"#),
            ("200 OK", r#"{"token":""}"#),
        ] {
            let (addr, request) = one_shot(status, "", body).await;
            let result = exchange(
                &http,
                &format!("http://{addr}/v1/identity"),
                "ID",
                None,
                "KEY",
            )
            .await;
            assert!(result.is_err(), "{status} {body}");
            let _ = request.await;
        }
    }

    #[tokio::test]
    async fn an_oversize_token_service_body_is_rejected_while_reading() {
        let big: &'static str = Box::leak(
            "x".repeat(crate::identity::MAX_BODY_BYTES + 1)
                .into_boxed_str(),
        );
        let (addr, request) = one_shot("200 OK", "", big).await;
        let http = crate::identity::http_client().expect("client");
        let result = exchange(
            &http,
            &format!("http://{addr}/v1/identity"),
            "ID",
            None,
            "KEY",
        )
        .await;
        assert!(result.is_err());
        let _ = request.await;
    }

    #[tokio::test]
    async fn redirects_are_not_followed() {
        let followed = TcpListener::bind("127.0.0.1:0").await.expect("bind follow");
        let followed_addr = followed.local_addr().expect("addr");
        let (addr, _request) = one_shot(
            "302 Found",
            &format!("Location: http://{followed_addr}/elsewhere\r\n"),
            "",
        )
        .await;
        let http = crate::identity::http_client().expect("client");
        let result = exchange(
            &http,
            &format!("http://{addr}/v1/identity"),
            "ID",
            None,
            "KEY",
        )
        .await;
        assert!(result.is_err());
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(100), followed.accept())
                .await
                .is_err(),
            "the redirect target must never be requested"
        );
    }
}
