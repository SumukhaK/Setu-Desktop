//! OIDC Authorization Code + PKCE: verifier/challenge, authorize URL, the
//! loopback callback, and the code/refresh exchanges.

use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const CALLBACK_PAGE: &str = "<!doctype html><meta charset=\"utf-8\"><title>Setu</title><p>Sign-in received. You can close this tab and return to Setu.</p>";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum OidcError {
    IssuerRejected,
}

/// A PKCE verifier and its S256 challenge. No `Debug`: the verifier is a
/// single-use credential (AD-5).
pub struct Pkce {
    verifier: String,
    challenge: String,
}

impl Pkce {
    pub fn verifier(&self) -> &str {
        &self.verifier
    }

    pub fn challenge(&self) -> &str {
        &self.challenge
    }
}

/// 32 random bytes as a 43-character base64url verifier, and its S256
/// challenge (RFC 7636).
pub fn generate_pkce() -> Option<Pkce> {
    let verifier = random_token()?;
    let challenge = code_challenge(&verifier);
    Some(Pkce {
        verifier,
        challenge,
    })
}

/// 32 random bytes, base64url without padding.
pub fn random_token() -> Option<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).ok()?;
    Some(URL_SAFE_NO_PAD.encode(bytes))
}

pub fn code_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

pub struct AuthorizeParams<'a> {
    pub client_id: &'a str,
    pub redirect_uri: &'a str,
    pub scopes: &'a [String],
    pub state: &'a str,
    pub nonce: &'a str,
    pub challenge: &'a str,
}

/// Exactly the eight parameters of the Authorization Code + PKCE request.
pub fn authorize_url(endpoint: &str, params: &AuthorizeParams<'_>) -> String {
    let scope = params.scopes.join(" ");
    format!(
        "{endpoint}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&nonce={}&code_challenge={}&code_challenge_method=S256",
        encode(params.client_id),
        encode(params.redirect_uri),
        encode(&scope),
        encode(params.state),
        encode(params.nonce),
        encode(params.challenge),
    )
}

fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub enum CallbackOutcome {
    Code(String),
    Cancelled,
    TimedOut,
}

/// One `GET /callback`; other paths get 404 and the listener keeps waiting,
/// as does a wrong or missing `state` (400).
pub async fn wait_for_callback(
    listener: TcpListener,
    expected_state: &str,
    timeout: Duration,
) -> CallbackOutcome {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        let Ok(Ok((mut stream, _))) = tokio::time::timeout_at(deadline, listener.accept()).await
        else {
            return CallbackOutcome::TimedOut;
        };
        let handled = tokio::time::timeout(
            Duration::from_secs(5),
            handle_callback(&mut stream, expected_state),
        )
        .await;
        if let Ok(Some(outcome)) = handled {
            return outcome;
        }
    }
}

async fn handle_callback(
    stream: &mut tokio::net::TcpStream,
    expected_state: &str,
) -> Option<CallbackOutcome> {
    let mut buffer = [0u8; 8192];
    let mut bytes = Vec::new();
    loop {
        let read = stream.read(&mut buffer).await.ok()?;
        if read == 0 {
            return None;
        }
        bytes.extend_from_slice(&buffer[..read]);
        if bytes.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
        if bytes.len() >= buffer.len() {
            break;
        }
    }
    let head = String::from_utf8_lossy(&bytes);
    let mut parts = head.lines().next()?.split_whitespace();
    let method = parts.next()?;
    let target = parts.next()?;
    let path = target.split('?').next().unwrap_or("");
    if method != "GET" || path != "/callback" {
        write_page(stream, "404 Not Found", "Not found.").await;
        return None;
    }
    let query = target.split_once('?').map_or("", |(_, query)| query);
    let state = query_value(query, "state");
    if state.as_deref() != Some(expected_state) {
        write_page(stream, "400 Bad Request", "Invalid request.").await;
        return None;
    }
    if query_value(query, "error").as_deref() == Some("access_denied") {
        write_page(stream, "200 OK", CALLBACK_PAGE).await;
        return Some(CallbackOutcome::Cancelled);
    }
    let Some(code) = query_value(query, "code").filter(|code| !code.is_empty()) else {
        write_page(stream, "400 Bad Request", "Invalid request.").await;
        return None;
    };
    write_page(stream, "200 OK", CALLBACK_PAGE).await;
    Some(CallbackOutcome::Code(code))
}

async fn write_page(stream: &mut tokio::net::TcpStream, status: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

fn query_value(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then(|| percent_decode(value))
    })
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 <= bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    index += 3;
                    continue;
                }
            }
            b'+' => {
                out.push(b' ');
                index += 1;
                continue;
            }
            byte => {
                out.push(byte);
                index += 1;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The tokens the app may keep in memory. No `Debug` (AD-5).
pub struct Tokens {
    pub id_token: String,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct TokenResponse {
    id_token: Option<String>,
    access_token: Option<String>,
    refresh_token: Option<String>,
}

pub async fn exchange_code(
    http: &reqwest::Client,
    endpoint: &str,
    code: &str,
    redirect_uri: &str,
    client_id: &str,
    verifier: &str,
) -> Result<Tokens, OidcError> {
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("client_id", client_id),
        ("code_verifier", verifier),
    ];
    post_tokens(http, endpoint, &form).await
}

pub async fn refresh_tokens(
    http: &reqwest::Client,
    endpoint: &str,
    client_id: &str,
    refresh_token: &str,
) -> Result<Tokens, OidcError> {
    let form = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", client_id),
    ];
    post_tokens(http, endpoint, &form).await
}

async fn post_tokens(
    http: &reqwest::Client,
    endpoint: &str,
    form: &[(&str, &str)],
) -> Result<Tokens, OidcError> {
    let response = http
        .post(endpoint)
        .form(form)
        .send()
        .await
        .map_err(|_| OidcError::IssuerRejected)?;
    if !response.status().is_success() {
        return Err(OidcError::IssuerRejected);
    }
    let body = response
        .bytes()
        .await
        .map_err(|_| OidcError::IssuerRejected)?;
    if body.len() > crate::identity::MAX_BODY_BYTES {
        return Err(OidcError::IssuerRejected);
    }
    let parsed: TokenResponse =
        serde_json::from_slice(&body).map_err(|_| OidcError::IssuerRejected)?;
    let id_token = parsed
        .id_token
        .filter(|token| !token.is_empty())
        .ok_or(OidcError::IssuerRejected)?;
    Ok(Tokens {
        id_token,
        access_token: parsed.access_token.filter(|token| !token.is_empty()),
        refresh_token: parsed.refresh_token.filter(|token| !token.is_empty()),
    })
}

/// Read the `sub` from an OIDC ID token. The signature is not verified here:
/// the org token service is the relying party (see the PR trade-offs).
pub fn id_token_subject(id_token: &str) -> Option<String> {
    let mut parts = id_token.split('.');
    parts.next()?;
    let payload = parts.next()?;
    let decoded = URL_SAFE_NO_PAD.decode(payload).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
    let subject = value.get("sub")?.as_str()?;
    (!subject.is_empty()).then(|| subject.to_owned())
}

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
    async fn malformed_percent_escapes_are_400_and_the_listener_keeps_waiting() {
        for value in ["%", "%A", "%ZZ"] {
            let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
            let addr = listener.local_addr().expect("addr");
            let waiting = tokio::spawn(async move {
                wait_for_callback(listener, "STATE", Duration::from_secs(2)).await
            });
            let target = format!("/callback?code=C&state={value}");
            let response = callback_request(addr, &target).await;
            assert!(response.starts_with("HTTP/1.1 400"), "{value}: {response}");
            let ok = callback_request(addr, "/callback?code=OK&state=STATE").await;
            assert!(ok.starts_with("HTTP/1.1 200"), "{value}: {ok}");
            match waiting.await.expect("wait task") {
                CallbackOutcome::Code(code) => assert_eq!(code, "OK"),
                _ => panic!("expected the next valid callback for {value}"),
            }
        }
    }

    #[tokio::test]
    async fn a_valid_percent_escape_is_decoded() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let waiting = tokio::spawn(async move {
            wait_for_callback(listener, "STATE", Duration::from_secs(2)).await
        });
        let response = callback_request(addr, "/callback?code=C%20D&state=STATE").await;
        assert!(response.starts_with("HTTP/1.1 200"));
        match waiting.await.expect("wait task") {
            CallbackOutcome::Code(code) => assert_eq!(code, "C D"),
            _ => panic!("expected the decoded code"),
        }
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

    #[tokio::test]
    async fn an_oversize_token_response_is_rejected_while_reading() {
        let big: &'static str = Box::leak(
            "x".repeat(crate::identity::MAX_BODY_BYTES + 1)
                .into_boxed_str(),
        );
        let (addr, request) = one_shot("200 OK", big).await;
        let http = crate::identity::http_client().expect("client");
        let result = exchange_code(
            &http,
            &format!("http://{addr}/token"),
            "C",
            "http://127.0.0.1:1/callback",
            "id",
            "verifier",
        )
        .await;
        assert!(result.is_err());
        let _ = request.await;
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
