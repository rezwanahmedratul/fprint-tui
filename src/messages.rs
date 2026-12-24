pub fn enroll_status_message(_result: &str) -> &'static str {
    todo!()
}

pub fn verify_status_message(_result: &str) -> &'static str {
    todo!()
}

pub fn error_message(_raw: &str) -> String {
    todo!()
}

pub fn is_already_enrolled_error(_raw: &str) -> bool {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_all_enroll_statuses() {
        let known = [
            "enroll-stage-passed",
            "enroll-completed",
            "enroll-retry-scan",
            "enroll-swipe-too-short",
            "enroll-finger-not-centered",
            "enroll-remove-and-retry",
            "enroll-duplicate",
            "enroll-data-full",
            "enroll-disconnected",
            "enroll-unknown-error",
        ];

        for code in known {
            let msg = enroll_status_message(code);
            assert!(!msg.is_empty(), "empty message for {code}");
            assert_ne!(msg, code, "untranslated message for {code}");
        }
        assert!(enroll_status_message("enroll-duplicate").contains("already enrolled"));
        assert!(enroll_status_message("enroll-data-full").contains("full"));
        assert!(!enroll_status_message("some-future-status").is_empty());
    }

    #[test]
    fn translates_all_verify_statuses() {
        let known = [
            "verify-match",
            "verify-no-match",
            "verify-retry-scan",
            "verify-swipe-too-short",
            "verify-finger-not-centered",
            "verify-remove-and-retry",
            "verify-disconnected",
            "verify-unknown-error",
        ];

        for code in known {
            let msg = verify_status_message(code);
            assert!(!msg.is_empty(), "empty message for {code}");
            assert_ne!(msg, code, "untranslated message for {code}");
        }
        assert!(verify_status_message("verify-match").contains("matched"));
        assert!(verify_status_message("verify-no-match").contains("not match"));
        assert!(!verify_status_message("some-future-status").is_empty());
    }

    #[test]
    fn translates_common_dbus_errors_and_detects_already_enrolled() {
        assert!(error_message("net.reactivated.Fprint.Error.AlreadyInUse").contains("in use"));
        assert!(error_message("net.reactivated.Fprint.Error.PermissionDenied").contains("denied"));
        assert!(error_message("net.reactivated.Fprint.Error.NoEnrolledPrints").contains("enrolled"));
        assert!(error_message("some unexpected dbus failure").contains("unexpected dbus failure"));

        assert!(is_already_enrolled_error("net.reactivated.Fprint.Error.AlreadyEnrolled"));
        assert!(is_already_enrolled_error("enroll-duplicate"));
        assert!(is_already_enrolled_error("Finger already enrolled"));
        assert!(!is_already_enrolled_error("net.reactivated.Fprint.Error.AlreadyInUse"));
    }
}
