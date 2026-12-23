//! The provisioned corporate profile and its validation.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::daemon::config::{authority_before, valid_port, validate_pin, validate_relay};

/// The validated corporate profile. No `Debug`: it holds the relay pin.
#[derive(Clone)]
pub struct CorporateProfile {
    pub org: String,
    pub org_slug: String,
    pub relay: String,
    pub relay_pin: String,
    /// Optional PEM file for a relay with a private certificate authority.
    pub relay_ca: Option<PathBuf>,
    pub policy_file: PathBuf,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub client_id: String,
    pub scopes: Vec<String>,
    pub redirect_port: u16,
    pub token_service_url: String,
}

#[derive(Deserialize)]
struct ProfileFile {
    version: u32,
    org: String,
    org_slug: String,
    relay: String,
    relay_pin: String,
    #[serde(default)]
    relay_ca: Option<PathBuf>,
    policy_file: PathBuf,
    oidc: OidcFile,
    token_service_url: String,
}

#[derive(Deserialize)]
struct OidcFile {
    authorization_endpoint: String,
    token_endpoint: String,
    client_id: String,
    scopes: Vec<String>,
    redirect_port: u16,
}

impl CorporateProfile {
    /// `SETU_CORP_PROFILE` (absolute) when set, else
    /// `<app-data>/setu/corporate-profile.json`. Missing or invalid is `None`.
    pub fn load(app_data: &Path) -> Option<Self> {
        let path = match std::env::var_os("SETU_CORP_PROFILE") {
            Some(value) if !value.is_empty() => {
                let path = PathBuf::from(value);
                if !path.is_absolute() {
                    return None;
                }
                path
            }
            _ => app_data.join("setu").join("corporate-profile.json"),
        };
        let text = std::fs::read_to_string(path).ok()?;
        Self::parse(&text)
    }

    /// Validate one profile document. Unknown fields are allowed.
    pub fn parse(text: &str) -> Option<Self> {
        let file: ProfileFile = serde_json::from_str(text).ok()?;
        Self::validate(file).ok()
    }

    fn validate(file: ProfileFile) -> Result<Self, ()> {
        if file.version != 1 {
            return Err(());
        }
        let org = file.org.trim();
        if org.is_empty() || org.chars().count() > 80 {
            return Err(());
        }
        // `Workspace::corporate` is the one slug rule.
        crate::daemon::Workspace::corporate(&file.org_slug).map_err(|_| ())?;

        let relay = validate_relay(file.relay.trim())
            .map_err(|_| ())?
            .ok_or(())?;
        if !relay.to_ascii_lowercase().starts_with("wss://") {
            return Err(());
        }
        let relay_pin = validate_pin(file.relay_pin.trim())
            .map_err(|_| ())?
            .ok_or(())?;

        readable_file(&file.policy_file)?;
        if let Some(relay_ca) = &file.relay_ca {
            readable_file(relay_ca)?;
        }

        let oidc = file.oidc;
        if !valid_endpoint(&oidc.authorization_endpoint)
            || !valid_endpoint(&oidc.token_endpoint)
            || !valid_endpoint(&file.token_service_url)
        {
            return Err(());
        }
        if oidc.client_id.trim().is_empty() {
            return Err(());
        }
        if oidc.scopes.is_empty()
            || oidc
                .scopes
                .iter()
                .any(|scope| scope.is_empty() || scope.chars().any(char::is_whitespace))
            || !oidc.scopes.iter().any(|scope| scope == "openid")
        {
            return Err(());
        }
        if !(1024..=65535).contains(&oidc.redirect_port) {
            return Err(());
        }

        Ok(Self {
            org: org.to_owned(),
            org_slug: file.org_slug,
            relay,
            relay_pin,
            relay_ca: file.relay_ca,
            policy_file: file.policy_file,
            authorization_endpoint: oidc.authorization_endpoint,
            token_endpoint: oidc.token_endpoint,
            client_id: oidc.client_id,
            scopes: oidc.scopes,
            redirect_port: oidc.redirect_port,
            token_service_url: file.token_service_url,
        })
    }
}

/// An absolute path to a regular file this user can open.
fn readable_file(path: &Path) -> Result<(), ()> {
    if !path.is_absolute() {
        return Err(());
    }
    let metadata = std::fs::metadata(path).map_err(|_| ())?;
    if !metadata.is_file() || std::fs::File::open(path).is_err() {
        return Err(());
    }
    Ok(())
}

/// An absolute `https` URL, or `http` only on loopback for the fixture.
fn valid_endpoint(value: &str) -> bool {
    if value.chars().any(char::is_whitespace) || value.contains('@') {
        return false;
    }
    let Some((scheme, rest)) = value.split_once("://") else {
        return false;
    };
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "https" && scheme != "http" {
        return false;
    }
    let (authority, _) = authority_before(rest, &['/', '?', '#']);
    let Some(host) = host_of(authority) else {
        return false;
    };
    if scheme == "http" {
        host.eq_ignore_ascii_case("127.0.0.1") || host.eq_ignore_ascii_case("localhost")
    } else {
        true
    }
}

fn host_of(authority: &str) -> Option<&str> {
    if authority.is_empty() {
        return None;
    }
    if let Some(rest) = authority.strip_prefix('[') {
        let (host, suffix) = rest.split_once(']')?;
        if host.is_empty() {
            return None;
        }
        if !suffix.is_empty() {
            let port = suffix.strip_prefix(':')?;
            if !valid_port(port) {
                return None;
            }
        }
        return Some(host);
    }
    if let Some((host, port)) = authority.rsplit_once(':') {
        if host.contains(':') {
            return None;
        }
        if host.is_empty() || !valid_port(port) {
            return None;
        }
        return Some(host);
    }
    if authority
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
    {
        Some(authority)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin() -> String {
        "0123456789abcdef".repeat(4)
    }

    fn policy() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("policy.json"), "{}").expect("policy file");
        dir
    }

    fn profile_json(policy: &std::path::Path) -> String {
        let policy = policy.join("policy.json");
        let policy = policy.to_string_lossy().replace('\\', "\\\\");
        let pin_value = pin();
        format!(
            r#"{{
              "version": 1,
              "org": "Northstar QA",
              "org_slug": "northstar-qa",
              "relay": "wss://relay.northstar.example:7000",
              "relay_pin": "{pin_value}",
              "policy_file": "{policy}",
              "oidc": {{
                "authorization_endpoint": "https://idp.example.com/authorize",
                "token_endpoint": "https://idp.example.com/token",
                "client_id": "setu-desktop",
                "scopes": ["openid", "profile", "email", "offline_access"],
                "redirect_port": 45871
              }},
              "token_service_url": "https://setu.example.com/v1/identity"
            }}"#
        )
    }

    #[test]
    fn a_valid_wss_pinned_profile_parses() {
        let dir = policy();
        let parsed = CorporateProfile::parse(&profile_json(dir.path())).expect("valid profile");
        assert_eq!(parsed.org, "Northstar QA");
        assert_eq!(parsed.org_slug, "northstar-qa");
        assert_eq!(parsed.relay, "wss://relay.northstar.example:7000");
        assert_eq!(parsed.relay_pin, pin());
        assert_eq!(parsed.redirect_port, 45871);
        assert!(parsed.scopes.contains(&"openid".to_owned()));
    }

    #[test]
    fn unknown_fields_are_allowed() {
        let dir = policy();
        let json = profile_json(dir.path()).replace('{', r#"{"future": {"x": 1},"#);
        assert!(CorporateProfile::parse(&json).is_some());
    }

    #[test]
    fn loopback_http_endpoints_are_allowed_for_the_fixture() {
        let dir = policy();
        let json = profile_json(dir.path())
            .replace(
                "https://idp.example.com/authorize",
                "http://127.0.0.1:9000/authorize",
            )
            .replace(
                "https://idp.example.com/token",
                "http://localhost:9000/token",
            )
            .replace(
                "https://setu.example.com/v1/identity",
                "http://127.0.0.1:9000/v1/identity",
            );
        assert!(CorporateProfile::parse(&json).is_some());
    }

    fn rejects(json: &str) {
        assert!(CorporateProfile::parse(json).is_none(), "accepted: {json}");
    }

    #[test]
    fn invalid_profiles_are_rejected() {
        let dir = policy();
        let valid = profile_json(dir.path());

        rejects(&valid.replace(r#""version": 1"#, r#""version": 2"#));
        rejects(&valid.replace("northstar-qa", "Northstar QA"));
        rejects(&valid.replace(r#""org": "Northstar QA""#, r#""org": """#));
        rejects(&valid.replace(&pin(), ""));
        rejects(&valid.replace(&pin(), &pin()[..63]));
        rejects(&valid.replace(
            "wss://relay.northstar.example:7000",
            "ws://relay.northstar.example:7000",
        ));
        rejects(&valid.replace(
            "wss://relay.northstar.example:7000",
            "relay.northstar.example:7000",
        ));
        rejects(&valid.replace(
            "https://idp.example.com/authorize",
            "http://idp.example.com/authorize",
        ));
        rejects(&valid.replace(
            "https://setu.example.com/v1/identity",
            "http://setu.example.com/v1/identity",
        ));
        rejects(&valid.replace(
            r#""scopes": ["openid", "profile", "email", "offline_access"]"#,
            r#""scopes": ["profile"]"#,
        ));
        rejects(&valid.replace(
            r#""scopes": ["openid", "profile", "email", "offline_access"]"#,
            r#""scopes": ["open id"]"#,
        ));
        rejects(&valid.replace(r#""redirect_port": 45871"#, r#""redirect_port": 80"#));
    }

    #[test]
    fn an_optional_relay_ca_must_be_a_readable_absolute_file() {
        let dir = policy();
        let with_ca = |path: &str| {
            let path = path.replace('\\', "\\\\");
            profile_json(dir.path()).replacen(
                "\"policy_file\"",
                &format!("\"relay_ca\": \"{path}\", \"policy_file\""),
                1,
            )
        };
        let ca = dir.path().join("relay-ca.pem");
        rejects(&with_ca(&ca.to_string_lossy()));
        std::fs::write(&ca, "pem").expect("ca file");
        let parsed = CorporateProfile::parse(&with_ca(&ca.to_string_lossy())).expect("valid");
        assert_eq!(parsed.relay_ca, Some(ca));
        rejects(&with_ca("relay-ca.pem"));
        assert_eq!(
            CorporateProfile::parse(&profile_json(dir.path()))
                .expect("valid without a CA")
                .relay_ca,
            None
        );
    }

    #[test]
    fn a_missing_or_unreadable_policy_file_is_rejected() {
        let dir = policy();
        let valid = profile_json(dir.path());
        let missing = dir.path().join("missing.json");
        let missing = missing.to_string_lossy().replace('\\', "\\\\");
        let policy = dir.path().join("policy.json");
        let policy = policy.to_string_lossy().replace('\\', "\\\\");
        rejects(&valid.replace(&policy, &missing));
        std::fs::remove_file(dir.path().join("policy.json")).expect("remove policy");
        rejects(&valid);
    }
}
