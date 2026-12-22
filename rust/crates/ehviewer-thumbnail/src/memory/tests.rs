use super::*;

#[test]
fn the_budget_is_a_quarter_of_the_memory_class() {
    assert_eq!(MemoryBudget::plan(256 << 20, false).bytes, 64 << 20);
}

#[test]
fn a_device_with_low_ram_gets_fifteen_percent() {
    assert_eq!(MemoryBudget::plan(1000, true).bytes, 150);
}

#[test]
fn an_unknown_memory_class_is_two_hundred_fifty_six_mebibytes() {
    assert_eq!(MemoryBudget::plan(0, false).bytes, 64 << 20);
    assert_eq!(MemoryBudget::plan(-1, false).bytes, 64 << 20);
}
