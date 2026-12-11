# StateForge Protocol repository instructions

Read root `STATEFORGE_DPT.md` for the shared milestone declaration and
generated delivery snapshot, not an editable local implementation ledger.
For every milestone assignment, read and follow
`.agents/skills/stateforge-dpt-milestone/SKILL.md`. It applies equally to
agents reached through `AGENTS.md` or `CLAUDE.md`.

Use `stateforge-protocol-development` for SFP contracts or integrations and
`stateforge-documentation` for documentation structure, writing, versioning,
and visuals. Use `stateforge-pr-review` when drafting a PR description or
assisting a review. For Rust design, implementation, packaging, and review,
apply the shared `stateforge-rust-development` skill first, then
`stateforge-protocol-rust-development` alongside the Protocol skill. The
shared skill defines engineering standards; the Protocol Rust skill defines
contract ownership.
These engineering skills live under `.claude/skills/`.

## Delivery discipline

- Work only on the human-selected Issue and its mapped DPT step. Use the
  Issue's acceptance criteria for implementation and DPT for ownership,
  prerequisites, and the declared result. Ask about material disagreements.
- Follow `stateforge-dpt-milestone` for dependency checks, branch context,
  verification, scoped local commits, and the human handoff. Never infer the
  assignment from queue order or start a later milestone opportunistically.
- Humans own pushing, Issue/PR mutations, PR creation, formal review, and
  merging. Local implementation commits are allowed; they do not complete a
  step. End with verification evidence and a human-readable PR draft.
- Do not edit `STATEFORGE_DPT.md`, its manifest/revision/statuses, or SQLite to
  record implementation progress. Plan changes are managed through DPT in a
  separate human-requested workflow.
- A step is delivered only after its correctly associated PR has been
  reviewed by a human and merged into the intended integration branch.
  DPT reconciliation records the GitHub-derived state. A local commit,
  passing tests, an approval, or a closed Issue alone is not completion.
- This project's current source/integration branch is `mvp/implementation`.
  Prefer the human-selected Issue branch and DPT's declared branch; never use
  descriptive placeholders such as "Existing work" as branch names.
  Issue and PR titles currently use `[TASK][MVP] Title`.

## MVP boundary

The active phase is SFP, the local Agent-to-Provider protocol. SF-AOP and the
StateForge Control Plane are mandatory MVP phases, but SF-AOP is not yet
designed. SFP implementation will inform that design. Never classify either
phase as optional, post-MVP, or excluded.

Do not introduce SF-AOP schemas or Control Plane APIs in an SFP pull request.
Their detailed PR plans will be written after the local SFP phase.

The local SFP phase must work across Protocol, Provider, and Agent, including
backup-engine-backed backup and disaster recovery. Only afterward are the
SF-AOP contracts and Control Plane milestones defined from that proven
behavior. The end-to-end MVP must let a trigger create a coordinated snapshot
and use that snapshot for disaster recovery. These are product-level exit
conditions, not permission to implement additional milestones.

## Repository boundary

This repository contains the authoritative Protocol Buffer sources and the
`stateforge-protocol` Rust crate that implements the contract. Messages are
validated as typed values in Rust; JSON Schemas remain only for documents that
are JSON rather than protobuf. It ships no Python package; Python consumers stay on
an earlier Protocol revision until they are migrated. It contains no Agent
client behavior, Provider server runtime, third-party integration,
BackupEngine, or Control Plane logic.

Operations are namespaced string identifiers rather than a closed enum.
Profiles and Contracts are managed by the Control Plane using concrete
operation and trigger schemas. SFP carries no Provider-owned Profile claims.

Edit `.proto` sources first. Rust protobuf and gRPC types are generated from
them at build time and are never checked in. Keep `.proto` sources, schemas,
contract constants, and shared fixtures synchronized in the same PR.

Endpoint discovery is a filesystem contract and health uses the standard gRPC
health service; neither requires a custom StateForge protobuf merely to make
the procedure list appear uniform.

## Review and verification

- Review the wire semantics, compatibility, field ownership, presence rules,
  idempotency, and error mapping for the active plan item.
- Tests are automated behavioral gates. Do not substitute manual experiments
  or qualitatively review test files unless requested.
- Run Buf lint, format, and breaking checks plus `cargo fmt`, Clippy with
  warnings denied, `cargo test` on stable and Rust 1.85, and `cargo doc`.
- Preserve unrelated files, including the untracked `.idea/` directory.
