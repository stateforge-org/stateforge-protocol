---
name: stateforge-documentation
description: Write, restructure, or review StateForge Protocol documentation, including versioned plain-Markdown procedure and reference pages, Mermaid diagrams, and the crate's rustdoc API documentation.
---

# StateForge Documentation

Write documentation as a public product surface. A reader should be able to
learn the protocol, find the Rust API that implements it, and understand its
failure behavior without knowing the internal development plan or repository
history.

Documentation has two parts:

- **Prose:** versioned plain-Markdown pages under `docs/vX.Y.Z/`, readable on
  GitHub without a site build.
- **API reference:** rustdoc on the `stateforge-protocol` crate, built with
  `cargo doc`.

Use this skill together with `stateforge-protocol-development` when a page
describes SFP semantics.

## Establish the source of truth

Before editing a procedure page, inspect the current version of:

- the procedure's protobuf or filesystem schema;
- its `sfp::<procedure>::v1` module: `contract` constants and validation;
- any JSON Schema under `schemas/` for a non-protobuf document;
- focused Rust tests, shared fixtures, and established error mappings; and
- the preceding and following procedures in the SFP lifecycle.

Document implemented behavior. Do not infer semantics from an old design
document, milestone text, diagram, or similarly named field when current code
and tests define the contract more precisely. If the implementation and public
contract materially disagree, surface the disagreement instead of writing
around it.

## Write for the reader

- Open with the procedure's purpose and where it fits in the lifecycle. State
  the useful positive contract before listing exclusions.
- Use plain, direct language. Define a concept before presenting its detailed
  rules. Explain why a rule matters when the reason is not obvious.
- Keep paragraphs focused on one idea. Replace dense runs of independent rules
  with a table, diagram, short example, or named subsection.
- Avoid filler and text that merely narrates the interface.
- Do not expose internal planning language, unpublished specifications,
  milestone IDs, review history, or CI implementation detail as product
  documentation.
- Explain an ownership boundary only when it changes how a reader uses or
  implements the contract.
- Give each page one job; do not repeat the same explanation in the version
  home, procedure map, and procedure page.

Use consistent StateForge terms and capitalization: Agent, Provider, Control
Plane, StateForge Protocol, SFP, operation, trigger, session, endpoint, and
manifest. Preserve exact wire identifiers, field names, service names, and
status codes in code formatting.

## Organize the documentation by reader task

- `docs/vX.Y.Z/index.md` is the entry point for one contract version. Route
  readers by task and lifecycle phase with short link lists.
- `procedures/index.md` presents procedures in lifecycle order, grouped into
  connect, qualify, exchange, and recover.
- A procedure page prefers this order when the sections apply: purpose and
  lifecycle context; a Mermaid diagram; who implements it; the Rust API and
  canonical sources; the wire or filesystem contract; validation and ownership
  boundaries; outcomes, retries, replacement, or recovery. Do not force an
  irrelevant section to make pages identical.

Use only plain Markdown that GitHub renders: no site-specific HTML, admonition
syntax, content tabs, or embedded players. Use relative `.md` links within the
same version tree so a historical page never sends readers into another
version.

## Choose the smallest useful visual

- Use Mermaid for sequence diagrams, flowcharts, validation pipelines, and
  state transitions. Keep the source next to the prose it explains, with short
  labels.
- Use tables for exact mappings, field ownership, status behavior, limits, and
  valid versus invalid examples.
- Use a blockquote only for a genuinely important consequence.

A diagram must encode real contract information. Never add one only to make a
page look busy.

## Show developers how to use the contract

For each procedure, link the sources that actually exist and describe their
responsibility:

| Source | What to explain |
| --- | --- |
| `.proto` | Messages, field numbers, services, and RPC methods. |
| `contract` module | Limits, identifiers, and stable procedure constants. |
| Validation module | Context-independent semantic validation. |
| Schema under `schemas/` | Machine-readable shape of a non-protobuf JSON document. |

Make these boundaries explicit:

- generated protobuf types enforce wire types, not the full semantic contract;
- Protocol validators decide facts derivable from a message or document alone;
  and
- Agent and Provider runtimes decide facts that depend on live sessions,
  processes, filesystem state, retries, caches, admission, or local policy.

Keep examples small, in Rust, and centered on the public API being taught.
Examples should compile; prefer rustdoc examples so `cargo test` runs them.
Label protobuf JSON projections `Example ProtoJSON` and keep them complete
enough to pass the real contract.

## Verify

Run the focused Rust tests affected by factual changes, `cargo doc` with
warnings denied, and `git diff --check`. Check relative links and anchors, and
that Mermaid renders on GitHub. Report the exact checks that ran.

## Final review checklist

- The page has one clear reader job and begins with useful context.
- Statements match current contract sources and tests.
- Internal planning language and irrelevant exclusions are absent.
- Dense rules are decomposed into understandable concepts.
- Canonical sources and the Rust API are linked and explained.
- Links stay within the correct version tree.
- Rust tests, rustdoc, and diff checks pass.
