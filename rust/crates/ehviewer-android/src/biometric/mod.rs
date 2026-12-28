//! What a status of `BiometricManager.canAuthenticate` says about the device.

/// `BiometricManager.BIOMETRIC_SUCCESS`.
const SUCCESS: i32 = 0;

/// `BiometricManager.BIOMETRIC_STATUS_UNKNOWN`: older Android versions cannot
/// always tell.
const STATUS_UNKNOWN: i32 = -1;

/// `BiometricManager.BIOMETRIC_ERROR_HW_UNAVAILABLE`: try again later.
const ERROR_HW_UNAVAILABLE: i32 = 1;

/// Whether the device can authenticate, by `status`; `None` when the status
/// does not decide it.
#[must_use]
pub const fn support(status: i32) -> Option<bool> {
    match status {
        SUCCESS => Some(true),
        STATUS_UNKNOWN | ERROR_HW_UNAVAILABLE => None,
        _ => Some(false),
    }
}

#[cfg(test)]
mod tests {
    use super::support;

    #[test]
    fn only_a_definite_status_decides_the_support() {
        assert_eq!(support(0), Some(true));
        assert_eq!(support(-1), None);
        assert_eq!(support(1), None);
        // Unsupported, none enrolled, no hardware, security update required.
        for status in [-2, 11, 12, 15] {
            assert_eq!(support(status), Some(false), "{status}");
        }
    }
}
