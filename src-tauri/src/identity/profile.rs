//! The provisioned corporate profile and its validation.

// Implementation follows the failing tests below.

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
        format!(
            r#"{{
              "version": 1,
              "org": "Northstar QA",
              "org_slug": "northstar-qa",
              "relay": "wss://relay.northstar.example:7000",
              "relay_pin": "{pin}",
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
