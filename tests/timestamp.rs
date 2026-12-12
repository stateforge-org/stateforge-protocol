use serde_json::json;
use stateforge_protocol::sfp::timestamp::Timestamp;

#[test]
fn protojson_uses_utc_z_and_minimal_fraction_groups() {
    let base = 1_789_543_800; // 2026-09-16T07:30:00Z
    for (nanos, text) in [
        (0, "2026-09-16T07:30:00Z"),
        (500_000_000, "2026-09-16T07:30:00.500Z"),
        (1_000, "2026-09-16T07:30:00.000001Z"),
        (1, "2026-09-16T07:30:00.000000001Z"),
    ] {
        let timestamp = Timestamp {
            seconds: base,
            nanos,
        };
        assert_eq!(serde_json::to_value(timestamp).unwrap(), json!(text));
        assert_eq!(
            serde_json::from_value::<Timestamp>(json!(text)).unwrap(),
            timestamp
        );
    }
}

#[test]
fn offsets_are_normalized_and_out_of_range_values_are_rejected() {
    let parsed: Timestamp = serde_json::from_value(json!("2026-09-16T09:30:00+02:00")).unwrap();
    assert_eq!(
        serde_json::to_value(parsed).unwrap(),
        json!("2026-09-16T07:30:00Z")
    );
    assert!(
        serde_json::to_value(Timestamp {
            seconds: 0,
            nanos: -1
        })
        .is_err()
    );
    assert!(serde_json::from_value::<Timestamp>(json!("2026-09-16")).is_err());
}
