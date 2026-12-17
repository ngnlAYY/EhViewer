use ehviewer_reader::picture::{Alpha, Content, Format};

use super::*;

fn entry(size: u64) -> Arc<Entry> {
    let image = Image::new(Content {
        width: 1,
        height: 1,
        format: Format::Png,
        alpha: Alpha::Straight,
        residency: Residency::Software,
        frames: Vec::new(),
        plays: None,
    });
    Arc::new(Entry {
        image,
        pixels: PixelFormat::Rgba8888,
        residency: Residency::Software,
        disk_key: None,
        size,
    })
}

fn cache(limit: u64) -> MemoryCache {
    MemoryCache::new(MemoryBudget { bytes: limit })
}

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

#[test]
fn a_stored_entry_is_returned_and_counted() {
    let cache = cache(100);
    let stored = entry(40);
    cache.set("a", Arc::clone(&stored));
    assert!(Arc::ptr_eq(&cache.get("a").unwrap(), &stored));
    assert_eq!(cache.size(), 40);
    assert!(cache.get("b").is_none());
}

#[test]
fn the_least_recently_used_entry_goes_first() {
    let cache = cache(100);
    cache.set("a", entry(40));
    cache.set("b", entry(40));
    cache.get("a");
    cache.set("c", entry(40));
    assert_eq!(cache.size(), 80);
    assert!(cache.state.locked().strong.contains_key("a"));
    assert!(!cache.state.locked().strong.contains_key("b"));
}

#[test]
fn an_evicted_entry_stays_reachable_while_a_caller_holds_it() {
    let cache = cache(50);
    let held = entry(40);
    cache.set("a", Arc::clone(&held));
    cache.set("b", entry(40));
    assert!(Arc::ptr_eq(&cache.get("a").unwrap(), &held));
    assert_eq!(cache.size(), 40);
}

#[test]
fn an_evicted_entry_nobody_holds_is_gone() {
    let cache = cache(50);
    cache.set("a", entry(40));
    cache.set("b", entry(40));
    assert!(cache.get("a").is_none());
    assert!(!cache.state.locked().weak.contains_key("a"));
}

#[test]
fn replacing_an_entry_frees_its_size() {
    let cache = cache(100);
    cache.set("a", entry(40));
    cache.set("a", entry(10));
    assert_eq!(cache.size(), 10);
}

#[test]
fn an_entry_over_the_limit_is_only_kept_weakly() {
    let cache = cache(50);
    cache.set("a", entry(10));
    let big = entry(60);
    cache.set("a", Arc::clone(&big));
    assert_eq!(cache.size(), 0);
    assert!(Arc::ptr_eq(&cache.get("a").unwrap(), &big));
}

#[test]
fn trimming_evicts_down_to_the_size() {
    let cache = cache(100);
    cache.set("a", entry(30));
    cache.set("b", entry(30));
    cache.set("c", entry(30));
    cache.trim_to(45);
    assert_eq!(cache.size(), 30);
    cache.trim_to(100);
    assert_eq!(cache.size(), 30);
}

#[test]
fn clearing_drops_every_entry() {
    let cache = cache(100);
    let held = entry(30);
    cache.set("a", Arc::clone(&held));
    cache.set("b", entry(30));
    cache.trim_to(30);
    cache.clear();
    assert_eq!(cache.size(), 0);
    assert!(cache.get("a").is_none());
    assert!(cache.get("b").is_none());
}

#[test]
fn repeated_touches_and_evictions_compact_order_and_weak_tables() {
    let cache = cache(50);
    cache.set("hot", entry(20));
    for _ in 0..75 {
        assert!(cache.get("hot").is_some());
    }
    for i in 0..70 {
        let key = format!("k{i}");
        cache.set(&key, entry(40));
    }
    assert!(cache.state.locked().order.len() < 75);
    assert!(cache.state.locked().weak.len() < 64);
}
