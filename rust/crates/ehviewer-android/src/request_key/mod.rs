//! The activity result registry keys of the pickers and permission requests.

use std::hash::{BuildHasher, RandomState};
use std::sync::LazyLock;

/// A value of its own in every process.
static PROCESS: LazyLock<u64> = LazyLock::new(|| RandomState::new().hash_one(0_u8));

/// The registry key of the request with the ticket `number`.
///
/// The ticket numbers start again in every process, and the registry keeps a
/// result that arrives after its process ended and hands it to the next
/// registration of its key, so the key names the process too.
#[must_use]
pub fn request_key(number: u64) -> String {
    format!("ehviewer-effect#{:016x}#{number}", *PROCESS)
}

#[cfg(test)]
mod tests {
    use super::request_key;

    #[test]
    fn a_key_names_its_process_and_its_ticket() {
        let key = request_key(3);
        assert_eq!(key, request_key(3));
        assert_ne!(key, request_key(4));
        let parts: Vec<_> = key.split('#').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!((parts[0], parts[2]), ("ehviewer-effect", "3"));
        assert_eq!(parts[1].len(), 16);
    }
}
