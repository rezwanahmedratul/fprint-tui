pub fn enroll_status_message(result: &str) -> &'static str {
    match result {
        "enroll-stage-passed" => "Scan accepted. Lift and scan again.",
        "enroll-completed" => "Enrollment completed.",
        "enroll-retry-scan" => "Scan not recognized. Please try again.",
        "enroll-swipe-too-short" => "Swipe was too short. Try a slower, fuller swipe.",
        "enroll-finger-not-centered" => "Finger was not centered. Please center it on the reader.",
        "enroll-remove-and-retry" => "Please remove your finger and try again.",
        "enroll-duplicate" => "This finger is already enrolled in another slot.",
        "enroll-data-full" => "Reader storage is full. Delete an enrolled print first.",
        "enroll-disconnected" => "Reader was disconnected during enrollment.",
        "enroll-unknown-error" => "Enrollment failed due to an unknown reader error.",
        _ => "Enrollment status updated.",
    }
}

pub fn verify_status_message(result: &str) -> &'static str {
    match result {
        "verify-match" => "Fingerprint matched.",
        "verify-no-match" => "Fingerprint did not match.",
        "verify-retry-scan" => "Scan not recognized. Please try again.",
        "verify-swipe-too-short" => "Swipe was too short. Try a slower, fuller swipe.",
        "verify-finger-not-centered" => "Finger was not centered. Please center it on the reader.",
        "verify-remove-and-retry" => "Please remove your finger and try again.",
        "verify-disconnected" => "Reader was disconnected during verification.",
        "verify-unknown-error" => "Verification failed due to an unknown reader error.",
        _ => "Verification status updated.",
    }
}

pub fn error_message(raw: &str) -> String {
    if raw.contains("AlreadyInUse") {
        "Reader is currently in use by another application (e.g. sudo or lockscreen).".to_string()
    } else if raw.contains("PermissionDenied") {
        "Permission denied by fprintd / Polkit.".to_string()
    } else if raw.contains("NoEnrolledPrints") {
        "No enrolled fingerprints found for this user.".to_string()
    } else if raw.contains("NoSuchDevice") {
        "No default fingerprint reader found.".to_string()
    } else if raw.contains("AlreadyEnrolled") {
        "This finger slot is already enrolled.".to_string()
    } else if raw.contains("ClaimDevice") {
        "Reader is not claimed for this operation.".to_string()
    } else {
        raw.to_string()
    }
}

pub fn is_already_enrolled_error(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    raw.contains("AlreadyEnrolled")
        || raw.contains("enroll-duplicate")
        || lower.contains("already enrolled")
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
