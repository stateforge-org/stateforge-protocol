//! Inspect embedded Manifest JSON Schemas without retrieving anything.
//!
//! Schemas may not declare `$id` and may reference only fragments of
//! themselves.
//!
//! Every object subschema becomes a node identified by its JSON pointer. The
//! graph records which nodes describe the same instance (applicators and
//! references) and which describe nested instances, so `writeOnly` secrecy
//! can be propagated before checking for value annotations.

use std::collections::{HashMap, VecDeque};

use serde_json::{Map, Value};

use super::validation::{
    JSON_SCHEMA_DRAFT_2020_12_URI, ManifestValidationError, ManifestViolation,
};

const SCHEMA_MAPS: [&str; 5] = [
    "$defs",
    "definitions",
    "properties",
    "patternProperties",
    "dependentSchemas",
];
const SCHEMA_LISTS: [&str; 4] = ["allOf", "anyOf", "oneOf", "prefixItems"];
const SCHEMA_SINGLE: [&str; 11] = [
    "additionalProperties",
    "unevaluatedProperties",
    "propertyNames",
    "items",
    "unevaluatedItems",
    "contains",
    "not",
    "if",
    "then",
    "else",
    "contentSchema",
];
const SAME_INSTANCE: [&str; 8] = [
    "allOf",
    "anyOf",
    "oneOf",
    "not",
    "if",
    "then",
    "else",
    "dependentSchemas",
];
const VALUE_ANNOTATIONS: [&str; 4] = ["default", "examples", "const", "enum"];

struct SchemaGraph<'a> {
    nodes: Vec<&'a Map<String, Value>>,
    index: HashMap<String, usize>,
    children: Vec<Vec<usize>>,
    same_instance: Vec<Vec<usize>>,
}

pub(super) fn inspect_schema(
    document: &Value,
    path: &str,
    maximum_nodes: usize,
) -> Result<(), ManifestValidationError> {
    let reject = |violation| ManifestValidationError::new(path, violation);
    let mut graph = collect(document, maximum_nodes).map_err(reject)?;
    resolve_local_references(document, &mut graph).map_err(reject)?;
    reject_secret_value_annotations(&graph).map_err(reject)
}

fn collect(document: &Value, maximum_nodes: usize) -> Result<SchemaGraph<'_>, ManifestViolation> {
    let mut graph = SchemaGraph {
        nodes: Vec::new(),
        index: HashMap::new(),
        children: Vec::new(),
        same_instance: Vec::new(),
    };
    let mut edges = Vec::new();
    let mut pending = vec![(String::new(), document, None)];
    while let Some((pointer, value, parent)) = pending.pop() {
        let Value::Object(node) = value else {
            continue;
        };
        if node
            .get("$schema")
            .is_some_and(|dialect| dialect != JSON_SCHEMA_DRAFT_2020_12_URI)
        {
            return Err(ManifestViolation::UnsupportedSchemaDialect);
        }
        if node.contains_key("$id") {
            return Err(ManifestViolation::SchemaIdentifier);
        }
        let key = graph.nodes.len();
        if key >= maximum_nodes {
            return Err(ManifestViolation::SchemaNodeLimit);
        }
        graph.nodes.push(node);
        graph.index.insert(pointer.clone(), key);
        graph.children.push(Vec::new());
        graph.same_instance.push(Vec::new());
        if let Some(edge) = parent {
            edges.push((edge, key));
        }
        for (keyword, child_value) in node {
            for (child_pointer, child) in candidates(&pointer, keyword, child_value) {
                pending.push((child_pointer, child, Some((key, keyword.as_str()))));
            }
        }
    }
    for ((parent, keyword), child) in edges {
        if keyword != "$defs" && keyword != "definitions" {
            graph.children[parent].push(child);
        }
        if SAME_INSTANCE.contains(&keyword) {
            link_same_instance(&mut graph, parent, child);
        }
    }
    Ok(graph)
}

fn candidates<'a>(pointer: &str, keyword: &str, value: &'a Value) -> Vec<(String, &'a Value)> {
    let base = format!("{pointer}/{}", escape(keyword));
    match value {
        Value::Object(entries) if SCHEMA_MAPS.contains(&keyword) => entries
            .iter()
            .map(|(name, child)| (format!("{base}/{}", escape(name)), child))
            .collect(),
        Value::Array(items) if SCHEMA_LISTS.contains(&keyword) => items
            .iter()
            .enumerate()
            .map(|(position, child)| (format!("{base}/{position}"), child))
            .collect(),
        _ if SCHEMA_SINGLE.contains(&keyword) => vec![(base, value)],
        _ => Vec::new(),
    }
}

fn resolve_local_references(
    document: &Value,
    graph: &mut SchemaGraph<'_>,
) -> Result<(), ManifestViolation> {
    let mut links = Vec::new();
    for (key, node) in graph.nodes.iter().enumerate() {
        for keyword in ["$ref", "$dynamicRef"] {
            let Some(reference) = node.get(keyword).and_then(Value::as_str) else {
                continue;
            };
            let target = resolve(document, graph, reference)?;
            if let Some(target) = target {
                links.push((key, target));
            }
        }
    }
    for (source, target) in links {
        graph.children[source].push(target);
        link_same_instance(graph, source, target);
    }
    Ok(())
}

/// Resolve a local reference to a schema node, or `None` for a boolean schema.
fn resolve(
    document: &Value,
    graph: &SchemaGraph<'_>,
    reference: &str,
) -> Result<Option<usize>, ManifestViolation> {
    let fragment = reference
        .strip_prefix('#')
        .ok_or(ManifestViolation::NonLocalReference)?;
    if fragment.is_empty() || fragment.starts_with('/') {
        let pointer =
            percent_decode(fragment).ok_or(ManifestViolation::UnresolvedLocalReference)?;
        return match document.pointer(&pointer) {
            None => Err(ManifestViolation::UnresolvedLocalReference),
            Some(Value::Bool(_)) => Ok(None),
            Some(_) => graph
                .index
                .get(&pointer)
                .copied()
                .map(Some)
                .ok_or(ManifestViolation::ReferenceNotSchema),
        };
    }
    graph
        .nodes
        .iter()
        .position(|node| {
            ["$anchor", "$dynamicAnchor"]
                .iter()
                .any(|keyword| node.get(*keyword).and_then(Value::as_str) == Some(fragment))
        })
        .map(Some)
        .ok_or(ManifestViolation::UnresolvedLocalReference)
}

fn reject_secret_value_annotations(graph: &SchemaGraph<'_>) -> Result<(), ManifestViolation> {
    let secrets: Vec<usize> = (0..graph.nodes.len())
        .filter(|&key| graph.nodes[key].get("writeOnly") == Some(&Value::Bool(true)))
        .collect();
    let effective = reachable(&secrets, &graph.same_instance);
    let mut parents = vec![Vec::new(); graph.nodes.len()];
    for (parent, children) in graph.children.iter().enumerate() {
        for &child in children {
            parents[child].push(parent);
        }
    }
    let roots: Vec<usize> = (0..graph.nodes.len())
        .filter(|&key| effective[key])
        .collect();
    let descendants = reachable(&roots, &graph.children);
    let ancestors = reachable(&roots, &parents);
    let protected = (0..graph.nodes.len()).filter(|&key| descendants[key] || ancestors[key]);
    for key in protected {
        if VALUE_ANNOTATIONS
            .iter()
            .any(|keyword| graph.nodes[key].contains_key(*keyword))
        {
            return Err(ManifestViolation::SecretValueAnnotations);
        }
    }
    Ok(())
}

fn reachable(roots: &[usize], edges: &[Vec<usize>]) -> Vec<bool> {
    let mut visited = vec![false; edges.len()];
    let mut pending: VecDeque<usize> = roots.iter().copied().collect();
    for &root in roots {
        visited[root] = true;
    }
    while let Some(node) = pending.pop_front() {
        for &next in &edges[node] {
            if !visited[next] {
                visited[next] = true;
                pending.push_back(next);
            }
        }
    }
    visited
}

fn link_same_instance(graph: &mut SchemaGraph<'_>, first: usize, second: usize) {
    graph.same_instance[first].push(second);
    graph.same_instance[second].push(first);
}

fn escape(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut position = 0;
    while position < bytes.len() {
        if bytes[position] == b'%' {
            let hex = text.get(position + 1..position + 3)?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            position += 3;
        } else {
            decoded.push(bytes[position]);
            position += 1;
        }
    }
    String::from_utf8(decoded).ok()
}
