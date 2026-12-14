use super::{ImportError, import::removed};
use std::io;

#[test]
fn deleting_the_scratch_copy_fails_only_for_errors_other_than_absence() {
    assert_eq!(removed(Ok(())), Ok(()));
    assert_eq!(removed(Err(io::ErrorKind::NotFound.into())), Ok(()));
    let error = removed(Err(io::ErrorKind::PermissionDenied.into())).unwrap_err();
    assert_eq!(error, ImportError::Cleanup);
    assert_eq!(error.to_string(), "scratch copy could not be deleted");
}
