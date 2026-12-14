use super::*;

mod legacy;

fn request() -> StorageRequest {
    StorageRequest {
        version: 1,
        modified: vec![],
        max_items: 0,
    }
}

#[test]
fn retention_is_stable_signed_and_never_subtracts_overflowing_timestamps() {
    let mut req = request();
    req.modified = vec![i64::MIN, 10, i64::MAX, 10, -1, 0];
    for (limit, expected) in [
        (2, vec![3, 5, 4, 0]),
        (0, vec![2, 1, 3, 5, 4, 0]),
        (-3, vec![2, 1, 3, 5, 4, 0]),
        (6, vec![]),
        (i32::MAX, vec![]),
    ] {
        req.max_items = limit;
        assert_eq!(plan(&req).unwrap().indices, expected);
    }
    req.modified.clear();
    assert!(plan(&req).unwrap().indices.is_empty());
}

#[test]
fn wire_roundtrips_and_empty_requests_are_valid() {
    let req = request();
    let encoded = serde_cbor::to_vec(&req).unwrap();
    let decoded: StorageRequest = serde_cbor::from_slice(&encoded).unwrap();
    let envelope = build_envelope(&decoded);
    assert!(envelope.is_ok());
    let encoded = serde_cbor::to_vec(&envelope).unwrap();
    assert_eq!(
        serde_cbor::from_slice::<ApiEnvelope<StoragePlan>>(&encoded).unwrap(),
        envelope
    );
}

#[test]
fn version_and_resource_ceilings_are_enforced() {
    let mut bad = request();
    bad.version = 2;
    assert!(build_envelope(&bad).error.is_some());
    let mut bad = request();
    bad.modified = vec![0; MAX_ITEMS + 1];
    assert!(plan(&bad).is_err());
}
