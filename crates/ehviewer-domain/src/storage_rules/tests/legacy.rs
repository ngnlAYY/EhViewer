use super::*;

#[test]
fn frozen_jvm_reference_matches_all_512_retention_cases() {
    for (case, line) in include_str!("../legacy_oracle.jsonl").lines().enumerate() {
        let value: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(value["operation"], "cleanup", "case {case}");
        let mut req = request();
        let expected: Vec<u32> = serde_json::from_value(value["expected"].clone()).unwrap();
        req.modified = serde_json::from_value(value["modified"].clone()).unwrap();
        req.max_items = serde_json::from_value(value["maxItems"].clone()).unwrap();
        assert_eq!(plan(&req).unwrap().indices, expected, "case {case}");
    }
}
