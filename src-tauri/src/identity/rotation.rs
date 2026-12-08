//! Refresh scheduling and one refresh attempt.

use std::path::Path;

use serde_json::json;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

use crate::identity::profile::CorporateProfile;
use crate::identity::{issuer_client, oidc, parse_token_info, token_file};
use crate::rpc::RpcClient;

/// Five minutes before expiry, clamped to `now`; an unparseable expiry has no
/// schedule.
pub fn next_refresh_at(expires_at: &str, now: OffsetDateTime) -> Option<OffsetDateTime> {
    let expiry = OffsetDateTime::parse(expires_at, &Rfc3339).ok()?;
    let target = expiry - time::Duration::minutes(5);
    Some(if target < now { now } else { target })
}

pub struct TickRequest<'a> {
    pub http: &'a reqwest::Client,
    pub profile: &'a CorporateProfile,
    pub public_key: &'a str,
    pub client: &'a RpcClient,
    pub identity_file: &'a Path,
    pub refresh_token: &'a str,
}

/// One refresh attempt. No `Debug`: it can carry the rotated refresh token.
pub enum TickOutcome {
    Refreshed {
        subject: String,
        expires_at: String,
        refresh_token: Option<String>,
    },
    NeedsSignIn,
}

/// OIDC refresh -> org token service -> `auth.set_token` -> identity file.
/// Any failure leaves the file untouched and asks for SSO.
pub async fn tick(request: TickRequest<'_>) -> TickOutcome {
    let Ok(tokens) = oidc::refresh_tokens(
        request.http,
        &request.profile.token_endpoint,
        &request.profile.client_id,
        request.refresh_token,
    )
    .await
    else {
        return TickOutcome::NeedsSignIn;
    };
    let Ok(setu) = issuer_client::exchange(
        request.http,
        &request.profile.token_service_url,
        &tokens.id_token,
        tokens.access_token.as_deref(),
        request.public_key,
    )
    .await
    else {
        return TickOutcome::NeedsSignIn;
    };
    let Ok(info) = request
        .client
        .call("auth.set_token", Some(json!({ "token": setu })))
        .await
    else {
        return TickOutcome::NeedsSignIn;
    };
    let Some(info) = parse_token_info(&info) else {
        return TickOutcome::NeedsSignIn;
    };
    if token_file::write(request.identity_file, &setu).is_err() {
        return TickOutcome::NeedsSignIn;
    }
    TickOutcome::Refreshed {
        subject: info.subject,
        expires_at: info.expires_at,
        refresh_token: tokens.refresh_token,
    }
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;
    use time::OffsetDateTime;

    use super::*;

    #[test]
    fn next_refresh_is_five_minutes_before_expiry() {
        let now = datetime!(2026-12-08 10:00:00 UTC);
        assert_eq!(
            next_refresh_at("2026-12-08T10:30:00Z", now),
            Some(datetime!(2026-12-08 10:25:00 UTC))
        );
    }

    #[test]
    fn next_refresh_clamps_to_now_when_the_deadline_has_passed() {
        let now = datetime!(2026-12-08 10:00:00 UTC);
        assert_eq!(next_refresh_at("2026-12-08T10:03:00Z", now), Some(now));
        assert_eq!(next_refresh_at("2026-12-08T09:00:00Z", now), Some(now));
    }

    #[test]
    fn an_unparseable_expiry_has_no_schedule() {
        let now = OffsetDateTime::now_utc();
        assert!(next_refresh_at("", now).is_none());
        assert!(next_refresh_at("tomorrow", now).is_none());
    }
}
