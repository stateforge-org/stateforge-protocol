//! Shared resource accounting before validation of JSON documents.

use std::error::Error;
use std::fmt;

/// Why a JSON resource budget was exceeded.
#[derive(Debug, PartialEq, Eq)]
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

/// Count nodes and estimated bytes for one JSON traversal.
///
/// Object keys count as string nodes. This estimate is separate from the
/// canonical encoder's exact byte limit.
pub struct JsonBudget {
    maximum_depth: usize,
    maximum_nodes: usize,
    remaining_nodes: usize,
    remaining_bytes: usize,
}

impl JsonBudget {
    /// Start an empty traversal with procedure-supplied limits.
    pub fn new(maximum_depth: usize, maximum_nodes: usize, maximum_bytes: usize) -> Self {
        Self {
            maximum_depth,
            maximum_nodes,
            remaining_nodes: maximum_nodes,
            remaining_bytes: maximum_bytes,
        }
    }

    /// Count a value or object key before charging its estimated size.
    pub fn node(&mut self) -> Result<(), JsonBudgetError> {
        self.remaining_nodes = self
            .remaining_nodes
            .checked_sub(1)
            .ok_or(JsonBudgetError::Resources)?;
        Ok(())
    }

    /// Charge container overhead and check nesting and direct entry counts.
    pub fn container(&mut self, depth: usize, entries: usize) -> Result<(), JsonBudgetError> {
        if depth > self.maximum_depth {
            return Err(JsonBudgetError::Nesting);
        }
        if entries > self.maximum_nodes {
            return Err(JsonBudgetError::Resources);
        }
        self.charge_with_delimiters(entries)
    }

    /// Charge a UTF-8 string and its delimiters.
    pub fn string(&mut self, utf8_bytes: usize) -> Result<(), JsonBudgetError> {
        self.charge_with_delimiters(utf8_bytes)
    }

    /// Charge a null, boolean, or numeric value in the estimate.
    pub fn scalar(&mut self) -> Result<(), JsonBudgetError> {
        self.charge_bytes(1)
    }

    /// Reject a known lower bound before converting the value to UTF-8.
    pub fn check_minimum_bytes(&self, bytes: usize) -> Result<(), JsonBudgetError> {
        if bytes > self.remaining_bytes {
            return Err(JsonBudgetError::Resources);
        }
        Ok(())
    }

    fn charge_with_delimiters(&mut self, bytes: usize) -> Result<(), JsonBudgetError> {
        self.charge_bytes(bytes.checked_add(2).ok_or(JsonBudgetError::Resources)?)
    }

    fn charge_bytes(&mut self, bytes: usize) -> Result<(), JsonBudgetError> {
        self.check_minimum_bytes(bytes)?;
        self.remaining_bytes -= bytes;
        Ok(())
    }
}
