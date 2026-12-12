//! Strict backend DAG validator: schema version, limits, unique IDs, registered node
//! types/ports, cycle detection (deterministic Kahn's sort), expression static validation,
//! and organization-scoped credential verification.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Serialize;

use crate::automation::expressions::validate_value_expressions;
use crate::automation::graph::{
    CURRENT_SCHEMA_VERSION, MAX_EDGES_PER_WORKFLOW, MAX_NODES_PER_WORKFLOW, WorkflowDefinition,
};
use crate::automation::runtime::NodeRegistry;
use crate::models::Credential;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ValidationIssue {
    pub code: String,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidatedGraph {
    pub topological_order: Vec<String>,
}

/// Validates graph structure, registered nodes/ports, expressions, and DAG acyclicity.
pub fn validate_graph(
    definition: &WorkflowDefinition,
    registry: &NodeRegistry,
) -> Result<ValidatedGraph, Vec<ValidationIssue>> {
    let mut issues = Vec::new();

    if definition.schema_version != CURRENT_SCHEMA_VERSION {
        issues.push(ValidationIssue {
            code: "unsupported_schema_version".into(),
            path: "schema_version".into(),
            message: format!(
                "Unsupported schema_version {}; expected {CURRENT_SCHEMA_VERSION}.",
                definition.schema_version
            ),
        });
    }

    if definition.nodes.is_empty() {
        issues.push(ValidationIssue {
            code: "empty_graph".into(),
            path: "nodes".into(),
            message: "Workflow must define at least one node.".into(),
        });
    }

    if definition.nodes.len() > MAX_NODES_PER_WORKFLOW {
        issues.push(ValidationIssue {
            code: "too_many_nodes".into(),
            path: "nodes".into(),
            message: format!("Workflow exceeds maximum of {MAX_NODES_PER_WORKFLOW} nodes."),
        });
    }

    if definition.edges.len() > MAX_EDGES_PER_WORKFLOW {
        issues.push(ValidationIssue {
            code: "too_many_edges".into(),
            path: "edges".into(),
            message: format!("Workflow exceeds maximum of {MAX_EDGES_PER_WORKFLOW} edges."),
        });
    }

    let mut nodes_by_id = HashMap::new();
    let mut trigger_count = 0usize;

    for (idx, node) in definition.nodes.iter().enumerate() {
        let path = format!("nodes[{idx}]");

        if !is_valid_node_id(&node.id) {
            issues.push(ValidationIssue {
                code: "invalid_node_id".into(),
                path: format!("{path}.id"),
                message: format!(
                    "Node ID `{}` must be 1..=80 ASCII alphanumeric, `_`, or `-` characters.",
                    node.id
                ),
            });
        }

        if nodes_by_id.insert(node.id.as_str(), node).is_some() {
            issues.push(ValidationIssue {
                code: "duplicate_node_id".into(),
                path: format!("{path}.id"),
                message: format!("Duplicate node ID `{}`.", node.id),
            });
        }

        if let Some(retry) = &node.retry
            && (retry.max_attempts == 0 || retry.max_attempts > 10)
        {
            issues.push(ValidationIssue {
                code: "invalid_retry_policy".into(),
                path: format!("{path}.retry.max_attempts"),
                message: "Retry max_attempts must be between 1 and 10.".into(),
            });
        }

        if let Some(timeout) = node.timeout_seconds
            && (timeout == 0 || timeout > 300)
        {
            issues.push(ValidationIssue {
                code: "invalid_timeout".into(),
                path: format!("{path}.timeout_seconds"),
                message: "Node timeout_seconds must be between 1 and 300.".into(),
            });
        }

        match registry.descriptor(&node.node_type, node.version) {
            Some(desc) => {
                if desc.category == "trigger" {
                    trigger_count += 1;
                }
            }
            None => {
                issues.push(ValidationIssue {
                    code: "unknown_node_type".into(),
                    path: format!("{path}.type"),
                    message: format!(
                        "Node type `{}` version {} is not registered.",
                        node.node_type, node.version
                    ),
                });
            }
        }

        if let Err(err) = validate_value_expressions(&node.config) {
            issues.push(ValidationIssue {
                code: "invalid_expression".into(),
                path: format!("{path}.config"),
                message: err.to_string(),
            });
        }
    }

    if trigger_count == 0 && !definition.nodes.is_empty() {
        issues.push(ValidationIssue {
            code: "missing_trigger".into(),
            path: "nodes".into(),
            message: "Workflow must include at least one trigger node.".into(),
        });
    }

    let mut in_degree: BTreeMap<String, usize> = definition
        .nodes
        .iter()
        .map(|n| (n.id.clone(), 0usize))
        .collect();
    let mut adjacency: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for (idx, edge) in definition.edges.iter().enumerate() {
        let path = format!("edges[{idx}]");

        if edge.source == edge.target {
            issues.push(ValidationIssue {
                code: "self_loop".into(),
                path: path.clone(),
                message: format!("Self-loop detected on node `{}`.", edge.source),
            });
            continue;
        }

        let Some(src_node) = nodes_by_id.get(edge.source.as_str()) else {
            issues.push(ValidationIssue {
                code: "unknown_edge_source".into(),
                path: format!("{path}.source"),
                message: format!("Edge source node `{}` does not exist.", edge.source),
            });
            continue;
        };

        let Some(dst_node) = nodes_by_id.get(edge.target.as_str()) else {
            issues.push(ValidationIssue {
                code: "unknown_edge_target".into(),
                path: format!("{path}.target"),
                message: format!("Edge target node `{}` does not exist.", edge.target),
            });
            continue;
        };

        if let Some(src_desc) = registry.descriptor(&src_node.node_type, src_node.version)
            && !src_desc
                .output_ports
                .iter()
                .any(|p| p.name == edge.source_port)
        {
            issues.push(ValidationIssue {
                code: "invalid_source_port".into(),
                path: format!("{path}.source_port"),
                message: format!(
                    "Node `{}` (`{}`) does not define output port `{}`.",
                    edge.source, src_node.node_type, edge.source_port
                ),
            });
        }

        if let Some(dst_desc) = registry.descriptor(&dst_node.node_type, dst_node.version)
            && !dst_desc
                .input_ports
                .iter()
                .any(|p| p.name == edge.target_port)
        {
            issues.push(ValidationIssue {
                code: "invalid_target_port".into(),
                path: format!("{path}.target_port"),
                message: format!(
                    "Node `{}` (`{}`) does not define input port `{}`.",
                    edge.target, dst_node.node_type, edge.target_port
                ),
            });
        }

        adjacency
            .entry(edge.source.clone())
            .or_default()
            .push(edge.target.clone());
        if let Some(deg) = in_degree.get_mut(&edge.target) {
            *deg += 1;
        }
    }

    // Kahn's topological sort with deterministic BTreeSet ordering.
    let mut ready: BTreeSet<String> = in_degree
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut order = Vec::with_capacity(definition.nodes.len());

    while let Some(node_id) = ready.pop_first() {
        order.push(node_id.clone());
        if let Some(targets) = adjacency.get(&node_id) {
            for target in targets {
                if let Some(deg) = in_degree.get_mut(target) {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.insert(target.clone());
                    }
                }
            }
        }
    }

    if order.len() != in_degree.len() {
        issues.push(ValidationIssue {
            code: "cycle_detected".into(),
            path: "edges".into(),
            message: "Workflow graph contains a cycle; only acyclic DAGs are permitted.".into(),
        });
    }

    if issues.is_empty() {
        Ok(ValidatedGraph {
            topological_order: order,
        })
    } else {
        Err(issues)
    }
}

/// Validates both static graph structure and organization-scoped credential ownership.
pub async fn validate_for_organization(
    organization_id: i64,
    definition: &WorkflowDefinition,
    registry: &NodeRegistry,
) -> laravel::Result<Result<ValidatedGraph, Vec<ValidationIssue>>> {
    let mut issues = match validate_graph(definition, registry) {
        Ok(_) => Vec::new(),
        Err(errs) => errs,
    };

    for (idx, node) in definition.nodes.iter().enumerate() {
        if let Some(cred_id) = node.credential_id {
            let found = Credential::first_where(
                Credential::id.eq(cred_id)
                    & Credential::organization_id.eq(organization_id)
                    & Credential::revoked_at.is_null(),
            )
            .await?;

            if found.is_none() {
                issues.push(ValidationIssue {
                    code: "invalid_credential_reference".into(),
                    path: format!("nodes[{idx}].credential_id"),
                    message: format!(
                        "Credential #{cred_id} does not exist or is revoked in this organization."
                    ),
                });
            }
        }
    }

    if issues.is_empty() {
        let validated = validate_graph(definition, registry).expect("already validated");
        Ok(Ok(validated))
    } else {
        Ok(Err(issues))
    }
}

fn is_valid_node_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
