use stateforge_protocol_core::sfp::json_budget::{JsonBudget, JsonBudgetError};

#[test]
fn object_key_and_value_are_nodes_and_utf8_is_charged_in_bytes() {
    let mut budget = JsonBudget::new(1, 3, 8);
    budget.node().unwrap();
    budget.container(1, 1).unwrap();
    budget.node().unwrap();
    budget.string("é".len()).unwrap();
    budget.node().unwrap();
    budget.scalar().unwrap();
    assert_eq!(
        budget.check_minimum_bytes(1),
        Err(JsonBudgetError::Resources)
    );
    assert_eq!(budget.scalar(), Err(JsonBudgetError::Resources));
    assert_eq!(budget.node(), Err(JsonBudgetError::Resources));
}

#[test]
fn excessive_depth_or_breadth_is_rejected_before_children() {
    let mut budget = JsonBudget::new(1, 2, usize::MAX);
    assert_eq!(budget.container(2, 0), Err(JsonBudgetError::Nesting));
    assert_eq!(budget.container(1, 3), Err(JsonBudgetError::Resources));
    assert_eq!(budget.string(usize::MAX), Err(JsonBudgetError::Resources));
}
