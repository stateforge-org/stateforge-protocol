use serde_json::json;
use stateforge_protocol::sfp::json_budget::{JsonBudgetError, require_bounded_json};

#[test]
fn object_keys_are_nodes_and_strings_are_charged_in_utf8_bytes() {
    // {"é": 1}: object (1 entry + 2) + key (2 bytes + 2) + scalar (1) = 8 bytes, 3 nodes.
    let value = json!({"é": 1});
    assert_eq!(require_bounded_json(&value, 1, 3, 8), Ok(()));
    assert_eq!(
        require_bounded_json(&value, 1, 3, 7),
        Err(JsonBudgetError::Resources)
    );
    assert_eq!(
        require_bounded_json(&value, 1, 2, 8),
        Err(JsonBudgetError::Resources)
    );
}

#[test]
fn nesting_is_limited_by_container_depth() {
    let value = json!([[1]]);
    assert_eq!(require_bounded_json(&value, 2, 10, 100), Ok(()));
    assert_eq!(
        require_bounded_json(&value, 1, 10, 100),
        Err(JsonBudgetError::Nesting)
    );
    assert_eq!(require_bounded_json(&json!("scalar"), 0, 1, 100), Ok(()));
}

#[test]
fn one_container_cannot_exceed_the_node_allowance() {
    let value = json!([1, 2, 3]);
    assert_eq!(
        require_bounded_json(&value, 1, 2, 100),
        Err(JsonBudgetError::Resources)
    );
}
