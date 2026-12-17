use super::*;

fn filled(max: usize, keys: &[i64]) -> SieveCache<i64, i64> {
    let mut cache = SieveCache::new(max);
    for key in keys {
        cache.put(*key, key * 10);
    }
    cache
}

#[test]
fn a_new_entry_over_the_bound_evicts_the_oldest_unvisited_entry() {
    let mut cache = filled(3, &[1, 2, 3]);
    cache.put(4, 40);
    assert_eq!(cache.len(), 3);
    assert!(cache.get(&1).is_none());
    assert_eq!(cache.get(&2), Some(&20));
    assert_eq!(cache.get(&4), Some(&40));
}

#[test]
fn a_visited_entry_survives_one_pass_and_loses_its_mark() {
    let mut cache = filled(3, &[1, 2, 3]);
    assert_eq!(cache.get(&1), Some(&10));
    cache.put(4, 40);
    assert_eq!(cache.get(&1), Some(&10));
    assert!(cache.get(&2).is_none());
    // The marks of 1 was read again above; 3 is the oldest unvisited entry now.
    cache.put(5, 50);
    assert!(cache.get(&3).is_none());
}

#[test]
fn the_hand_wraps_to_the_tail_when_every_entry_is_visited() {
    let mut cache = filled(2, &[1, 2]);
    cache.get(&1);
    cache.get(&2);
    cache.put(3, 30);
    assert_eq!(cache.len(), 2);
    assert!(cache.get(&1).is_none());
    assert_eq!(cache.get(&2), Some(&20));
    assert_eq!(cache.get(&3), Some(&30));
}

#[test]
fn the_hand_resumes_where_the_last_eviction_stopped() {
    let mut cache = filled(4, &[1, 2, 3, 4]);
    cache.get(&1);
    cache.put(5, 50);
    // 1 was cleared and skipped, 2 evicted; the hand now rests on 3's predecessor.
    assert!(cache.get(&2).is_none());
    cache.put(6, 60);
    assert!(cache.get(&3).is_none());
}

#[test]
fn replacing_a_value_keeps_the_place_and_returns_the_old_value() {
    let mut cache = filled(2, &[1, 2]);
    assert_eq!(cache.put(1, 11), Some(10));
    cache.put(3, 30);
    assert!(cache.get(&1).is_none());
    assert_eq!(cache.get(&2), Some(&20));
}

#[test]
fn a_value_can_be_changed_in_place() {
    let mut cache = filled(2, &[1]);
    *cache.get_mut(&1).unwrap() = 99;
    assert_eq!(cache.get(&1), Some(&99));
    assert!(cache.get_mut(&2).is_none());
}

#[test]
fn removing_an_entry_unlinks_it_and_reuses_its_slot() {
    let mut cache = filled(3, &[1, 2, 3]);
    assert_eq!(cache.remove(&2), Some(20));
    assert_eq!(cache.remove(&2), None);
    assert_eq!(cache.len(), 2);
    cache.put(4, 40);
    assert_eq!(cache.len(), 3);
    assert_eq!(cache.remove(&1), Some(10));
    assert_eq!(cache.remove(&4), Some(40));
    assert_eq!(cache.remove(&3), Some(30));
    assert!(cache.is_empty());
    cache.put(7, 70);
    assert_eq!(cache.get(&7), Some(&70));
}

#[test]
fn removing_the_entry_under_the_hand_moves_the_hand_back() {
    let mut cache = filled(3, &[1, 2, 3]);
    cache.get(&1);
    cache.put(4, 40);
    // The hand now rests on the entry before 2's old place.
    cache.remove(&3);
    cache.put(5, 50);
    assert_eq!(cache.len(), 3);
}

#[test]
fn a_bound_of_zero_holds_one_entry() {
    let mut cache = filled(0, &[1, 2]);
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.get(&2), Some(&20));
}
