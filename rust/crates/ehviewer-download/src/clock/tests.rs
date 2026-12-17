use super::{Clock, SystemClock};

#[test]
fn the_system_clock_reads_a_time_after_2020() {
    assert!(SystemClock.now_millis() > 1_577_836_800_000);
}
