//! Shared resource accounting before validation of JSON documents.

use std::error::Error;
use std::fmt;

use serde_json::Value;

/// Why a JSON resource budget was exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonBudgetError {
    /// Containers were nested beyond the allowed depth.
    Nesting,
    /// The node, breadth, or estimated byte allowance was exceeded.
    Resources,
}

impl fmt::Display for JsonBudgetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Nesting => "JSON nesting limit exceeded",
            Self::Resources => "JSON resource limit exceeded",
        })
    }
}

impl Error for JsonBudgetError {}

/// Reject JSON that exceeds a depth, node, or estimated-size budget.
///
/// Every value and object key is a node. The size estimate charges strings
/// their UTF-8 length plus delimiters, containers their entry count plus
/// delimiters, and other scalars one byte. It is separate from the canonical
/// encoder's exact output limit.
///
/// # Errors
///
/// Returns [`JsonBudgetError::Nesting`] when containers nest beyond
/// `maximum_depth`, and [`JsonBudgetError::Resources`] when the node count,
/// one container's entry count, or the estimated size exceeds its limit.
pub fn require_bounded_json(
    value: &Value,
    maximum_depth: usize,
    maximum_nodes: usize,
    maximum_bytes: usize,
) -> Result<(), JsonBudgetError> {
    let mut nodes = Allowance(maximum_nodes);
    let mut bytes = Allowance(maximum_bytes);
    let mut pending = vec![(Node::Value(value), 0)];
    while let Some((node, depth)) = pending.pop() {
        nodes.spend(1)?;
        match node {
            Node::Key(text) => bytes.spend(text.len().saturating_add(2))?,
            Node::Value(Value::String(text)) => bytes.spend(text.len().saturating_add(2))?,
            Node::Value(Value::Array(items)) => {
                container(
                    depth + 1,
                    items.len(),
                    maximum_depth,
                    maximum_nodes,
                    &mut bytes,
                )?;
                pending.extend(items.iter().map(|item| (Node::Value(item), depth + 1)));
            }
            Node::Value(Value::Object(entries)) => {
                container(
                    depth + 1,
                    entries.len(),
                    maximum_depth,
                    maximum_nodes,
                    &mut bytes,
                )?;
                for (key, item) in entries {
                    pending.push((Node::Key(key), depth + 1));
                    pending.push((Node::Value(item), depth + 1));
                }
            }
            Node::Value(_) => bytes.spend(1)?,
        }
    }
    Ok(())
}

enum Node<'a> {
    Key(&'a str),
    Value(&'a Value),
}

struct Allowance(usize);

impl Allowance {
    fn spend(&mut self, amount: usize) -> Result<(), JsonBudgetError> {
        self.0 = self
            .0
            .checked_sub(amount)
            .ok_or(JsonBudgetError::Resources)?;
        Ok(())
    }
}

fn container(
    depth: usize,
    entries: usize,
    maximum_depth: usize,
    maximum_nodes: usize,
    bytes: &mut Allowance,
) -> Result<(), JsonBudgetError> {
    if depth > maximum_depth {
        return Err(JsonBudgetError::Nesting);
    }
    if entries > maximum_nodes {
        return Err(JsonBudgetError::Resources);
    }
    bytes.spend(entries.saturating_add(2))
}
