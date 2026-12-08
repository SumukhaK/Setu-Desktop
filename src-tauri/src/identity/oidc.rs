//! OIDC Authorization Code + PKCE: verifier/challenge, authorize URL, the
//! loopback callback, and the code/refresh exchanges.

// Implementation follows the failing tests below.

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    use super::*;

    async fn read_request(stream: &mut TcpStream) -> String {
        let mut bytes = Vec::new();
        let mut buffer = [0u8; 1024];
        loop {
            let read = stream.read(&mut buffer).await.expect("read request");
            if read == 0 {
                break;
            }
            bytes.extend_from_slice(&buffer[..read]);
            if let Some(end) = find_headers_end(&bytes) {
                let text = String::from_utf8_lossy(&bytes[..end]).into_owned();
                let length = content_length(&text);
                while bytes.len() < end + length {
                    let read = stream.read(&mut buffer).await.expect("read body");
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

    fn find_headers_end(bytes: &[u8]) -> Option<usize> {
        bytes
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .map(|index| index + 4)
    }

    fn content_length(headers: &str) -> usize {
        headers
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0)
    }

    async fn respond(stream: &mut TcpStream, status: &str, body: &str) {
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream
            .write_all(response.as_bytes())
            .await
            .expect("write response");
        stream.shutdown().await.ok();
    }

    /// Serve one request and return its raw text plus the bound address.
    async fn one_shot(
        status: &'static str,
        body: &'static str,
    ) -> (std::net::SocketAddr, tokio::sync::oneshot::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.expect("accept");
            let request = read_request(&mut stream).await;
            let _ = tx.send(request);
            respond(&mut stream, status, body).await;
        });
        (addr, rx)
    }

    #[test]
    fn pkce_matches_rfc7636_appendix_b() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            code_challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        let generated = generate_pkce().expect("random PKCE");
        assert_eq!(generated.verifier().len(), 43);
        assert_eq!(generated.challenge().len(), 43);
        assert_eq!(generated.challenge(), code_challenge(generated.verifier()));
    }

    #[test]
    fn the_authorize_url_has_exactly_the_eight_parameters() {
        let url = authorize_url(
            "https://idp.example.com/authorize",
            &AuthorizeParams {
                client_id: "setu-desktop",
                redirect_uri: "http://127.0.0.1:45871/callback",
                scopes: &["openid".into(), "profile".into()],
                state: "STATE",
                nonce: "NONCE",
                challenge: "CHALLENGE",
            },
        );
        let query = url.split_once('?').expect("query").1;
        let pairs: Vec<(&str, &str)> = query
            .split('&')
            .map(|pair| pair.split_once('=').expect("pair"))
            .collect();
        assert_eq!(
            pairs.iter().map(|(key, _)| *key).collect::<Vec<_>>(),
            [
                "response_type",
                "client_id",
                "redirect_uri",
                "scope",
                "state",
                "nonce",
                "code_challenge",
                "code_challenge_method"
            ]
        );
        assert!(pairs.contains(&("response_type", "code")));
        assert!(pairs.contains(&("code_challenge_method", "S256")));
        assert!(pairs.contains(&("scope", "openid%20profile")));
        assert!(pairs.contains(&("redirect_uri", "http%3A%2F%2F127.0.0.1%3A45871%2Fcallback")));
    }

    async fn callback_request(addr: std::net::SocketAddr, target: &str) -> String {
        let mut stream = TcpStream::connect(addr).await.expect("connect callback");
        let request = format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        stream
            .write_all(request.as_bytes())
            .await
            .expect("write callback request");
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .await
            .expect("read callback response");
        response
    }

    #[tokio::test]
    async fn the_callback_accepts_the_right_state_and_code() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let waiting = tokio::spawn(async move {
            wait_for_callback(listener, "STATE", Duration::from_secs(2)).await
        });
        let response = callback_request(addr, "/callback?code=THE-CODE&state=STATE").await;
        assert!(response.starts_with("HTTP/1.1 200"));
        assert!(response.contains("Sign-in received"));
        assert!(!response.contains("THE-CODE"));
        assert!(!response.contains("STATE"));
        assert!(response.contains("Cache-Control: no-store"));
        assert!(response.contains("text/html; charset=utf-8"));
        match waiting.await.expect("wait task") {
            CallbackOutcome::Code(code) => assert_eq!(code, "THE-CODE"),
            _ => panic!("expected a code"),
        }
    }

    #[tokio::test]
    async fn a_wrong_state_is_400_and_ignored() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let waiting = tokio::spawn(async move {
            wait_for_callback(listener, "STATE", Duration::from_secs(2)).await
        });
        let wrong = callback_request(addr, "/callback?code=NO&state=OTHER").await;
        assert!(wrong.starts_with("HTTP/1.1 400"));
        let right = callback_request(addr, "/callback?code=YES&state=STATE").await;
        assert!(right.starts_with("HTTP/1.1 200"));
        match waiting.await.expect("wait task") {
            CallbackOutcome::Code(code) => assert_eq!(code, "YES"),
            _ => panic!("expected a code"),
        }
    }

    #[tokio::test]
    async fn other_paths_are_404_and_the_listener_keeps_waiting() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let waiting = tokio::spawn(async move {
            wait_for_callback(listener, "STATE", Duration::from_secs(2)).await
        });
        let other = callback_request(addr, "/favicon.ico").await;
        assert!(other.starts_with("HTTP/1.1 404"));
        let right = callback_request(addr, "/callback?code=C&state=STATE").await;
        assert!(right.starts_with("HTTP/1.1 200"));
        match waiting.await.expect("wait task") {
            CallbackOutcome::Code(code) => assert_eq!(code, "C"),
            _ => panic!("expected a code"),
        }
    }

    #[tokio::test]
    async fn a_denied_authorization_is_cancelled() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let waiting = tokio::spawn(async move {
            wait_for_callback(listener, "STATE", Duration::from_secs(2)).await
        });
        let response = callback_request(addr, "/callback?error=access_denied&state=STATE").await;
        assert!(response.starts_with("HTTP/1.1 200"));
        assert!(matches!(
            waiting.await.expect("wait task"),
            CallbackOutcome::Cancelled
        ));
    }

    #[tokio::test]
    async fn a_silent_callback_times_out() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        assert!(matches!(
            wait_for_callback(listener, "STATE", Duration::from_millis(100)).await,
            CallbackOutcome::TimedOut
        ));
    }

    #[tokio::test]
    async fn the_exchange_posts_the_form_fields_and_no_secret() {
        let (addr, request) = one_shot(
            "200 OK",
            r#"{"id_token":"ID","access_token":"A","refresh_token":"R"}"#,
        )
        .await;
        let http = crate::identity::http_client().expect("client");
        let tokens = exchange_code(
            &http,
            &format!("http://{addr}/token"),
            "THE-CODE",
            "http://127.0.0.1:45871/callback",
            "setu-desktop",
            "THE-VERIFIER",
        )
        .await
        .expect("exchange");
        assert_eq!(tokens.id_token, "ID");
        assert_eq!(tokens.access_token.as_deref(), Some("A"));
        assert_eq!(tokens.refresh_token.as_deref(), Some("R"));

        let request = request.await.expect("request");
        assert!(request.starts_with("POST /token HTTP/1.1"));
        assert!(request.contains("grant_type=authorization_code"));
        assert!(request.contains("code=THE-CODE"));
        assert!(request.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A45871%2Fcallback"));
        assert!(request.contains("client_id=setu-desktop"));
        assert!(request.contains("code_verifier=THE-VERIFIER"));
        assert!(!request.to_ascii_lowercase().contains("client_secret"));
    }

    #[tokio::test]
    async fn exchange_failures_are_issuer_rejected() {
        let http = crate::identity::http_client().expect("client");
        for (status, body) in [
            ("400 Bad Request", r#"{"id_token":"ID"}"#),
            ("500 Internal Server Error", r#"{"id_token":"ID"}"#),
            ("200 OK", "not json"),
            ("200 OK", r#"{"access_token":"A"}"#),
            ("200 OK", r#"{"id_token":""}"#),
        ] {
            let (addr, request) = one_shot(status, body).await;
            let result = exchange_code(
                &http,
                &format!("http://{addr}/token"),
                "C",
                "http://127.0.0.1:1/callback",
                "id",
                "verifier",
            )
            .await;
            assert!(result.is_err(), "{status} {body}");
            let _ = request.await;
        }
    }

    #[test]
    fn the_id_token_subject_is_read_without_verifying_the_signature() {
        let header = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode("{}");
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(r#"{"sub":"alice"}"#);
        assert_eq!(
            id_token_subject(&format!("{header}.{payload}.sig")).as_deref(),
            Some("alice")
        );
        assert!(id_token_subject("not-a-jwt").is_none());
        assert!(id_token_subject("a.b.c").is_none());
    }
}
