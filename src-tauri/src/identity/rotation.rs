//! Refresh scheduling and one refresh attempt.

// Implementation follows the failing tests below.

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
