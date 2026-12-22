//! The mutex keeps its value when a holder panics.

use std::sync::{Arc, Mutex};
use std::thread;

use ehviewer_locks::Locked;

#[test]
fn a_lock_whose_holder_panicked_still_gives_its_value() {
    let value = Arc::new(Mutex::new(1));
    *value.locked() += 1;
    let held = Arc::clone(&value);
    let holder = thread::spawn(move || {
        let _guard = held.locked();
        panic!("the holder panics");
    });
    assert!(holder.join().is_err());
    assert!(value.is_poisoned());
    assert_eq!(*value.locked(), 2);
}
