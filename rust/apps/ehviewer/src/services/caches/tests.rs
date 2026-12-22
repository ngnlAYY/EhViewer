use std::thread;

use super::joined;

#[test]
#[should_panic(expected = "the scan failed")]
fn a_panic_of_a_scanning_thread_continues_on_the_opening_thread() {
    thread::scope(|scope| joined::<()>(scope.spawn(|| panic!("the scan failed"))));
}
