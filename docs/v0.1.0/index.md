# SFP v0.1.0

This is the documentation for the `v0.1.0` wire contract. Choose the
path that matches what you need to do.

Code samples in the procedure pages still show the retired Python package.
Each is rewritten in Rust when its procedure moves to the Rust crate.

- [Follow the protocol lifecycle](procedures/index.md): Read the procedures in order, from endpoint discovery through recovery.
- [Keep ownership explicit](reference/responsibility-boundaries.md): See which guarantees belong to Protocol, Agent, and Provider code.
- [Handle errors correctly](reference/status-errors.md): Distinguish RPC failures, structured reasons, and business outcomes.
- [Protect the local boundary](reference/security-trust-boundary.md): Understand host trust, session fences, authorization, and secret handling.
- [Use precise SFP terminology](reference/glossary.md): Distinguish identities, sessions, declarations, evidence, and work state.

## Contract surface

- **Establish a session:** [Endpoint discovery](procedures/endpoint-discovery.md), [Bootstrap](bootstrap.md), and [Provider manifest exchange](procedures/provider-manifest.md)
- **Establish eligibility:** [Health monitoring](procedures/health.md) and [capability assessment](procedures/capability-assessment.md)
- **Exchange work:** [Operation admission](procedures/operation-admission.md), [progress and results](procedures/progress-results-cancellation.md), and [trigger publication](procedures/triggers.md)
- **Recover safely:** [Disconnection and recovery](procedures/disconnection-recovery.md)

## Verification

- [Understand every version](reference/versioning-compatibility.md): Keep package, wire, schema, and declaration versions distinct.
