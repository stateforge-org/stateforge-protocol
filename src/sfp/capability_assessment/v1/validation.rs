//! Semantic validation for Capability Assessment v1 messages.

use std::fmt;

use super::contract::{
    MAX_CONSTRAINTS_PER_OPERATION, MAX_EXECUTION_CONTEXT_CONTAINER_ENTRIES,
    MAX_EXECUTION_CONTEXT_JSON_DEPTH, MAX_OPERATION_IDENTIFIERS, MAX_REASONS_PER_OPERATION,
    MAX_REQUIREMENT_FINDINGS_PER_OPERATION,
};
use super::{
    AssessCapabilitiesRequest, AssessCapabilitiesResponse, CapabilityFinding, RequirementState,
    SupportState,
};
use crate::sfp::field::{self, FieldError, FieldRule};
use crate::sfp::json_value::{JsonValueLimits, JsonValueViolation, check_struct};
use crate::sfp::primitives::{is_dotted_identifier, is_sha256_digest, is_versioned_identifier};

const EXECUTION_CONTEXT_LIMITS: JsonValueLimits = JsonValueLimits {
    max_depth: MAX_EXECUTION_CONTEXT_JSON_DEPTH,
    max_entries: MAX_EXECUTION_CONTEXT_CONTAINER_ENTRIES,
    max_property_name_code_points: 128,
    max_string_code_points: 2048,
};

/// Assessment data violates the v1 contract. Rejected values are never echoed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityAssessmentValidationError {
    field: &'static str,
    violation: CapabilityViolation,
}

impl CapabilityAssessmentValidationError {
    fn new(field: &'static str, violation: CapabilityViolation) -> Self {
        Self { field, violation }
    }

    /// The rejected field, such as `response.findings.supportState`.
    pub fn field(&self) -> &str {
        self.field
    }

    pub fn violation(&self) -> &CapabilityViolation {
        &self.violation
    }
}

impl From<FieldError> for CapabilityAssessmentValidationError {
    fn from(error: FieldError) -> Self {
        Self::new(error.field, CapabilityViolation::Field(error.rule))
    }
}

impl fmt::Display for CapabilityAssessmentValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.field, self.violation)
    }
}

impl std::error::Error for CapabilityAssessmentValidationError {}

/// The rule an assessment message or exchange violated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityViolation {
    Field(FieldRule),
    ExecutionContext(JsonValueViolation),
    /// A finding's support state contradicts its requirements, constraints, or reasons.
    InconsistentSupportState,
    /// A response fence differs from the request it answers.
    Mismatch,
    /// The Provider reused the request identity as its assessment identity.
    AssessmentIdentityReused,
    MissingFindings,
    AdditionalFindings,
    FindingOrder,
}

impl fmt::Display for CapabilityViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Field(rule) => rule.fmt(formatter),
            Self::ExecutionContext(violation) => violation.fmt(formatter),
            Self::InconsistentSupportState => {
                formatter.write_str("support state contradicts the finding details")
            }
            Self::Mismatch => formatter.write_str("does not match the request"),
            Self::AssessmentIdentityReused => {
                formatter.write_str("must be minted independently of the request")
            }
            Self::MissingFindings => formatter.write_str("findings are missing"),
            Self::AdditionalFindings => {
                formatter.write_str("findings contain additional operations")
            }
            Self::FindingOrder => formatter.write_str("findings are not in request order"),
        }
    }
}

type Result<T = ()> = std::result::Result<T, CapabilityAssessmentValidationError>;

fn fail(field: &'static str, violation: CapabilityViolation) -> Result {
    Err(CapabilityAssessmentValidationError::new(field, violation))
}

/// Validate every context-independent assessment request obligation.
///
/// # Errors
///
/// Returns a [`CapabilityAssessmentValidationError`] naming the rejected field.
pub fn validate_assess_capabilities_request(request: &AssessCapabilitiesRequest) -> Result {
    field::uuid(
        "request.assessmentRequestId",
        &request.assessment_request_id,
    )?;
    field::uuid(
        "request.expectedProviderInstanceId",
        &request.expected_provider_instance_id,
    )?;
    field::allocated_generation(
        "request.expectedEndpointGeneration",
        request.expected_endpoint_generation,
    )?;
    field::session("request.expectedSessionId", &request.expected_session_id)?;
    field::format(
        "request.expectedManifestRevision",
        is_sha256_digest(&request.expected_manifest_revision),
    )?;
    let context = field::present(
        "request.executionContext",
        request.execution_context.as_ref(),
    )?;
    check_struct(context, &EXECUTION_CONTEXT_LIMITS).map_err(|violation| {
        CapabilityAssessmentValidationError::new(
            "request.executionContext",
            CapabilityViolation::ExecutionContext(violation),
        )
    })?;
    let operations = &request.operation_identifiers;
    field::count(
        "request.operationIdentifiers",
        operations.len(),
        1,
        MAX_OPERATION_IDENTIFIERS,
    )?;
    field::format(
        "request.operationIdentifiers",
        operations
            .iter()
            .all(|operation| is_versioned_identifier(operation)),
    )?;
    field::unique("request.operationIdentifiers", operations)?;
    Ok(())
}

/// Validate every context-independent assessment response obligation.
///
/// # Errors
///
/// Returns a [`CapabilityAssessmentValidationError`] naming the rejected field.
pub fn validate_assess_capabilities_response(response: &AssessCapabilitiesResponse) -> Result {
    field::uuid(
        "response.assessmentRequestId",
        &response.assessment_request_id,
    )?;
    field::uuid(
        "response.providerInstanceId",
        &response.provider_instance_id,
    )?;
    field::allocated_generation("response.endpointGeneration", response.endpoint_generation)?;
    field::session("response.sessionId", &response.session_id)?;
    field::format(
        "response.manifestRevision",
        is_sha256_digest(&response.manifest_revision),
    )?;
    field::uuid("response.assessmentId", &response.assessment_id)?;
    field::timestamp(
        "response.assessmentTimestamp",
        response.assessment_timestamp.as_ref(),
    )?;
    field::count(
        "response.findings",
        response.findings.len(),
        1,
        MAX_OPERATION_IDENTIFIERS,
    )?;
    for finding in &response.findings {
        validate_finding(finding)?;
    }
    field::unique(
        "response.findings.operationIdentifier",
        response
            .findings
            .iter()
            .map(|finding| &finding.operation_identifier),
    )?;
    Ok(())
}

/// Validate a request, its response, and their correlation and coverage.
///
/// # Errors
///
/// Returns a [`CapabilityAssessmentValidationError`] for the first violation.
pub fn validate_assessment_exchange(
    request: &AssessCapabilitiesRequest,
    response: &AssessCapabilitiesResponse,
) -> Result {
    validate_assess_capabilities_request(request)?;
    validate_assess_capabilities_response(response)?;
    let fences = [
        (
            request.assessment_request_id == response.assessment_request_id,
            "exchange.assessmentRequestId",
        ),
        (
            request.expected_provider_instance_id == response.provider_instance_id,
            "exchange.providerInstanceId",
        ),
        (
            request.expected_endpoint_generation == response.endpoint_generation,
            "exchange.endpointGeneration",
        ),
        (
            request.expected_session_id == response.session_id,
            "exchange.sessionId",
        ),
        (
            request.expected_manifest_revision == response.manifest_revision,
            "exchange.manifestRevision",
        ),
    ];
    for (matches, field) in fences {
        if !matches {
            return fail(field, CapabilityViolation::Mismatch);
        }
    }
    if response.assessment_id == request.assessment_request_id {
        return fail(
            "exchange.assessmentId",
            CapabilityViolation::AssessmentIdentityReused,
        );
    }

    let returned: Vec<&String> = response
        .findings
        .iter()
        .map(|finding| &finding.operation_identifier)
        .collect();
    if !request
        .operation_identifiers
        .iter()
        .all(|operation| returned.contains(&operation))
    {
        return fail("exchange.findings", CapabilityViolation::MissingFindings);
    }
    if !returned
        .iter()
        .all(|operation| request.operation_identifiers.contains(operation))
    {
        return fail("exchange.findings", CapabilityViolation::AdditionalFindings);
    }
    if !returned
        .iter()
        .copied()
        .eq(request.operation_identifiers.iter())
    {
        return fail("exchange.findings", CapabilityViolation::FindingOrder);
    }
    Ok(())
}

fn validate_finding(finding: &CapabilityFinding) -> Result {
    field::format(
        "response.findings.operationIdentifier",
        is_versioned_identifier(&finding.operation_identifier),
    )?;
    field::known(
        "response.findings.supportState",
        finding.support_state,
        SupportState::Unspecified,
    )?;

    field::count(
        "response.findings.requirementFindings",
        finding.requirement_findings.len(),
        0,
        MAX_REQUIREMENT_FINDINGS_PER_OPERATION,
    )?;
    for requirement in &finding.requirement_findings {
        field::format(
            "response.findings.requirementFindings.requirementId",
            is_dotted_identifier(&requirement.requirement_id),
        )?;
        field::known(
            "response.findings.requirementFindings.state",
            requirement.state,
            RequirementState::Unspecified,
        )?;
        field::length(
            "response.findings.requirementFindings.description",
            &requirement.description,
            1,
            2048,
        )?;
        field::length(
            "response.findings.requirementFindings.versionConstraint",
            &requirement.version_constraint,
            0,
            255,
        )?;
    }
    field::unique(
        "response.findings.requirementFindings.requirementId",
        finding
            .requirement_findings
            .iter()
            .map(|item| &item.requirement_id),
    )?;

    field::count(
        "response.findings.reasons",
        finding.reasons.len(),
        0,
        MAX_REASONS_PER_OPERATION,
    )?;
    for reason in &finding.reasons {
        field::format(
            "response.findings.reasons.reasonCode",
            is_dotted_identifier(&reason.reason_code),
        )?;
        field::length(
            "response.findings.reasons.explanation",
            &reason.explanation,
            1,
            1024,
        )?;
    }
    field::unique(
        "response.findings.reasons.reasonCode",
        finding.reasons.iter().map(|item| &item.reason_code),
    )?;

    field::count(
        "response.findings.constraints",
        finding.constraints.len(),
        0,
        MAX_CONSTRAINTS_PER_OPERATION,
    )?;
    for constraint in &finding.constraints {
        field::format(
            "response.findings.constraints.constraintId",
            is_dotted_identifier(&constraint.constraint_id),
        )?;
        field::length(
            "response.findings.constraints.value",
            &constraint.value,
            0,
            512,
        )?;
        field::length(
            "response.findings.constraints.explanation",
            &constraint.explanation,
            1,
            1024,
        )?;
    }
    field::unique(
        "response.findings.constraints.constraintId",
        finding.constraints.iter().map(|item| &item.constraint_id),
    )?;

    if !support_state_is_consistent(finding) {
        return fail(
            "response.findings.supportState",
            CapabilityViolation::InconsistentSupportState,
        );
    }
    Ok(())
}

/// SUPPORTED carries no unmet requirement; SUPPORTED_WITH_REQUIREMENTS carries
/// an unmet requirement or a constraint; UNSUPPORTED and INDETERMINATE carry a
/// reason.
fn support_state_is_consistent(finding: &CapabilityFinding) -> bool {
    let unmet = finding.requirement_findings.iter().any(|requirement| {
        matches!(
            RequirementState::try_from(requirement.state),
            Ok(RequirementState::Unsatisfied | RequirementState::Unknown)
        )
    });
    match SupportState::try_from(finding.support_state) {
        Ok(SupportState::Supported) => !unmet,
        Ok(SupportState::SupportedWithRequirements) => unmet || !finding.constraints.is_empty(),
        Ok(SupportState::Unsupported | SupportState::Indeterminate) => !finding.reasons.is_empty(),
        _ => false,
    }
}
