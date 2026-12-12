---
name: stateforge-protocol-rust-development
description: Design, implement, test, or package the stateforge-protocol Rust crate, the single implementation of SFP contract behavior. Use alongside stateforge-protocol-development for SFP semantics and ownership.
---

# StateForge Protocol Rust Development

Implement Protocol behavior once, in the `stateforge-protocol` Rust crate.
There are no language bindings. Python consumers stay on an earlier Protocol
revision until they are migrated to Rust.

Read and follow [the shared Rust engineering standard](../stateforge-rust-development/SKILL.md)
before designing, implementing, packaging, testing, or reviewing Rust code.
This skill adds Protocol-specific ownership rules.

## Establish scope and authority

Before editing:

1. Read `AGENTS.md`, `CLAUDE.md`, root `STATEFORGE_DPT.md`, and the selected
   Issue's acceptance criteria and mapped DPT step.
2. Read `stateforge-protocol-development` for the active SFP procedure,
   ownership, and wire semantics.
3. Inspect the crate, build script, tests, and CI before choosing where code
   belongs.
4. Keep changes within the Protocol repository and selected milestone.

Use the source appropriate to each contract:

- `.proto` files are authoritative for protobuf messages and services. Rust
  types are generated from them at build time; never check in or hand-edit
  generated code.
- Validate protobuf messages as typed values in the procedure's validation
  module, with errors that name the field and rule. Do not project a message
  to JSON to validate it against a JSON Schema; that would make a second
  structural authority beside `.proto`.
- Use ProtoJSON only where the contract is JSON: fingerprint and revision
  preimages (RFC 8785) and content that is JSON by nature, such as embedded
  JSON Schemas and payloads. Keep a JSON Schema file under `schemas/` only for
  a document that is not a protobuf message, such as the endpoint descriptor.
- Keep shared conformance vectors under `tests/fixtures/` language-neutral and
  run them against the Rust implementation.

Preserve required SFP wire behavior and compatibility. Do not preserve an old
API merely for compatibility: this is the MVP.

## Structure Protocol code deliberately

- The crate lives at the repository root. Resolve `proto/`, `schemas/`, and
  fixtures from `CARGO_MANIFEST_DIR`, never from a repository-local Cargo
  config, so downstream path and git dependencies build.
- Mirror the SFP procedure and version hierarchy: `sfp::<procedure>::v1` holds
  the generated types, its `contract` constants, and its semantic validation.
  Shared mechanics live directly under `sfp`. Do not implement Agent or
  Provider runtime state in these modules.

## Test the contract

- Test contract behavior in Rust, including valid inputs, malformed inputs,
  limits, serialization, and compatibility cases that apply to the contract.
- Prove downstream use: a crate outside this repository must build against
  the package without Python.
- Keep Buf compatibility checks in the verification path whenever `.proto`
  sources change.

The baseline commands are:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
cargo test --doc --locked
cargo +1.85.0 test --all-targets --locked
cargo doc --no-deps --locked
```

Report checks that could not run.

## Keep ownership and delivery boundaries

- Protocol owns SFP wire contracts, generated protocol types, and
  context-independent contract behavior.
- Agent and Provider Runtime own their orchestration, execution, and local
  lifecycle behavior. Do not move those concerns into this crate.
- Follow the selected DPT milestone. Humans own pushing, PR creation, formal
  review, and merging; local implementation and verification do not complete a
  DPT step.

Consult the current official references when needed:

- [The Cargo Book](https://doc.rust-lang.org/cargo/)
- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
