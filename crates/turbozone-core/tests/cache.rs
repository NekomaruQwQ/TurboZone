//! Public-contract tests for the sequence-tagged cache's liveness rules.
//!
//! The Windows backend's program-cache retention depends on two properties: a
//! hit refreshes the entry's sequence, and eviction keeps entries whose
//! sequence equals the threshold. These tests observe returned values and
//! factory calls rather than internal storage so the cache can change
//! representation without weakening either property.

use turbozone_core::util::Cache;

#[test]
fn get_or_insert_refreshes_sequence_on_hit() {
    let mut cache = Cache::new();
    let _ = cache.get_or_insert(1u64, "key", || "cached");
    let _ = cache.get_or_insert(
        3,
        "key",
        || panic!("a hit must not evaluate its factory"));

    cache.evict_before(3);

    let value = cache.get_or_insert(
        4,
        "key",
        || panic!("the refreshed entry must survive eviction"));
    assert_eq!(*value, "cached");
}

#[test]
fn evict_before_removes_only_entries_below_threshold() {
    let mut cache = Cache::new();
    let _ = cache.get_or_insert(1u64, "older", || "old value");
    let _ = cache.get_or_insert(2, "threshold", || "threshold value");
    let _ = cache.get_or_insert(3, "newer", || "new value");

    cache.evict_before(2);

    let older = *cache.get_or_insert(4, "older", || "recreated");
    let threshold = *cache.get_or_insert(
        4,
        "threshold",
        || panic!("threshold entry must remain cached"));
    let newer = *cache.get_or_insert(
        4,
        "newer",
        || panic!("newer entry must remain cached"));
    assert_eq!(
        (older, threshold, newer),
        ("recreated", "threshold value", "new value"));
}
