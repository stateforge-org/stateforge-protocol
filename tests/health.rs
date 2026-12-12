use std::collections::HashSet;
use std::path::Path;

use serde_json::Value;
use stateforge_protocol::sfp::health::{
    AUTHORITATIVE_WATCH_SERVICE, HEALTH_STATUS_NAMES, MAX_DIAGNOSTIC_CODE_POINTS,
    PROVIDER_HEALTH_SERVICE, SFP_SERVICE_NAMES, STANDARD_HEALTH_SERVICE,
};
use stateforge_protocol::sfp::shared_endpoint::{
    MAX_PROVIDER_RECEIVE_BYTES, MAX_PROVIDER_SEND_BYTES, PROCEDURE_LIMITS,
};

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/health")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).expect("read Health fixture"))
        .expect("parse Health fixture")
}

#[test]
fn registry_uses_standard_health_and_every_sfp_service() {
    let registry = fixture("registry.json");
    assert_eq!(registry["wireService"], STANDARD_HEALTH_SERVICE);
    assert_eq!(registry["providerHealthService"], PROVIDER_HEALTH_SERVICE);
    assert_eq!(
        registry["authoritativeWatchService"],
        AUTHORITATIVE_WATCH_SERVICE
    );
    assert_eq!(
        registry["registeredServices"],
        serde_json::json!(SFP_SERVICE_NAMES)
    );
    assert_eq!(registry["statuses"], serde_json::json!(HEALTH_STATUS_NAMES));
}

#[test]
fn diagnostic_boundary_matches_the_shared_vectors() {
    let boundaries = fixture("scenarios.json")["diagnosticBoundaries"].clone();
    assert_eq!(
        boundaries,
        serde_json::json!([
            {"codePoints": MAX_DIAGNOSTIC_CODE_POINTS, "accepted": true},
            {"codePoints": MAX_DIAGNOSTIC_CODE_POINTS + 1, "accepted": false},
        ])
    );
}

#[test]
fn shared_endpoint_inventory_lists_each_hosted_service_once() {
    let services: Vec<_> = PROCEDURE_LIMITS
        .iter()
        .map(|procedure| procedure.service_name)
        .collect();
    let unique: HashSet<_> = services.iter().copied().collect();
    assert_eq!(unique.len(), services.len());

    let mut expected: HashSet<_> = SFP_SERVICE_NAMES.into_iter().collect();
    expected.insert(STANDARD_HEALTH_SERVICE);
    assert_eq!(unique, expected);
}

#[test]
fn shared_endpoint_ceilings_are_the_largest_procedure_limits() {
    assert_eq!(MAX_PROVIDER_RECEIVE_BYTES, 8 * 1024 * 1024);
    assert_eq!(MAX_PROVIDER_SEND_BYTES, 16 * 1024 * 1024);
    for procedure in PROCEDURE_LIMITS {
        assert!(procedure.max_request_bytes <= MAX_PROVIDER_RECEIVE_BYTES);
        assert!(procedure.max_response_bytes <= MAX_PROVIDER_SEND_BYTES);
    }
}
