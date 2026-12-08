//! DT-14 corporate identity: profile, OIDC + PKCE, token service, token file,
//! and rotation. Nothing here holds a Tauri type (AD-1) and nothing derives
//! `Debug` while it can hold a token, verifier, code or the profile pin (AD-5).

pub mod issuer_client;
pub mod oidc;
pub mod profile;
pub mod rotation;
pub mod token_file;

/// HTTP responses are read whole, but never beyond this size.
pub const MAX_BODY_BYTES: usize = 64 * 1024;

/// Read a response body with a hard cap: a declared or streamed body larger
/// than [`MAX_BODY_BYTES`] is rejected before it is buffered.
pub async fn read_body(mut response: reqwest::Response) -> Option<Vec<u8>> {
    if response
        .content_length()
        .is_some_and(|length| length > MAX_BODY_BYTES as u64)
    {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    Some(body)
}

/// One HTTP client for every identity request: a 15 s timeout and no redirects.
pub fn http_client() -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
}

/// `auth.set_token` result minus `token_id` crossing the bridge. No `Debug`.
#[derive(Clone, PartialEq)]
pub struct TokenInfo {
    pub subject: String,
    pub expires_at: String,
    pub token_id: Option<String>,
}

/// Parse `{subject, token_id?, expires_at}`. A missing or empty subject or
/// expiry is a malformed result.
pub fn parse_token_info(value: &serde_json::Value) -> Option<TokenInfo> {
    let subject = value.get("subject").and_then(serde_json::Value::as_str)?;
    let expires_at = value
        .get("expires_at")
        .and_then(serde_json::Value::as_str)?;
    if subject.is_empty() || expires_at.is_empty() {
        return None;
    }
    let token_id = value
        .get("token_id")
        .and_then(serde_json::Value::as_str)
        .filter(|token_id| !token_id.is_empty())
        .map(str::to_owned);
    Some(TokenInfo {
        subject: subject.to_owned(),
        expires_at: expires_at.to_owned(),
        token_id,
    })
}
