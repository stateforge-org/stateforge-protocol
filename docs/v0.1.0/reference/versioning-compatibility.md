# Versioning and compatibility

StateForge uses several independent version identifiers because they answer
different questions. A crate upgrade does not automatically change the wire
contract, and a new operation identifier does not automatically require a new
SFP version.

The important rule is simple: compare each version only at the boundary that
owns it.

## Version map

- **<code>stateforge-protocol 0.1.0</code>:** Identifies the Rust crate. A consumer selects one exact commit through its dependency manifest; the crate version is never negotiated between an Agent and Provider.
- **<code>SFP 1.0</code>:** Selected during Bootstrap from the versions supported by both peers and fixed for the resulting session.
- **<code>*.v1</code>:** Names one versioned wire and Rust API family. Wire packages use <code>stateforge.sfp</code>; Rust paths use <code>stateforge_protocol::sfp</code>.
- **Schema <code>1</code>:** Identifies a particular descriptor or manifest document shape. Each schema is accepted or negotiated by its own procedure.

The complete set of versioned surfaces is:

| Surface | Current example | What it identifies | How it is selected |
| --- | --- | --- | --- |
| Documentation tree | `v0.1.0` | Documentation for one published contract release | The reader opens the matching `docs/<version>` directory |
| Rust crate | `stateforge-protocol` at a pinned `rev` | One reviewed source revision of the crate | The consumer's `Cargo.toml` and `Cargo.lock` |
| SFP wire contract | `1.0` | The protocol spoken by one Agent–Provider session | Bootstrap chooses the highest version supported by both peers |
| Protobuf package and Rust module | `stateforge.sfp.bootstrap.v1` / `stateforge_protocol::sfp::bootstrap::v1` | One versioned procedure API and service namespace | The implementation uses and registers that contract family |
| Endpoint descriptor schema | `"1"` | The filesystem document published before connection | The reader accepts exactly a schema it implements |
| Provider manifest schema | `1` | The declaration shape returned by Manifest Exchange | The Provider chooses the highest schema offered and supported |
| Agent software version | `agent_runtime.software_version` | The running Agent software release | Supplied by the Agent; required but never used to select the SFP wire version |
| Provider implementation | `1.0.0` | The running Provider software release | Declared by the Provider; never used as the SFP wire version |
| Operation or trigger identifier | `stateforge.git/reference.resolve@1` | One versioned domain action or event | Declared in the accepted manifest and matched exactly |

## How wire negotiation works

```mermaid
flowchart LR
    Agent["Agent offers<br/><code>1.0</code>"] --> Common{"Common wire<br/>version?"}
    Provider["Provider supports<br/><code>1.0</code>"] --> Common
    Common -->|Yes| Select["Select highest common<br/><code>1.0</code>"]
    Select --> Session["Bind session to<br/><code>SFP 1.0</code>"]
    Common -->|No| Reject["<code>UNIMPLEMENTED</code><br/>No session"]
```

The current contract defines SFP `1.0`, while the negotiation mechanism can
represent additional `major.minor` versions:

1. The Agent sends a nonempty, duplicate-free set of supported wire versions.
   Offer order carries no preference.
2. The Provider validates the request and intersects that set with its own
   supported versions.
3. The Provider selects the highest common `(major, minor)` pair and returns
   it in `HandshakeResponse`.
4. The Agent accepts the response only if the selected version was actually
   offered and every endpoint fence still matches.
5. That version belongs to the newly created session. Reconnection performs a
   new handshake and creates a fresh session.

Wire versions have no patch component. Patch versions belong to software
artifacts, not Agent–Provider negotiation.

If the peers have no version in common, the Provider returns
`UNIMPLEMENTED`. The Agent does not bind a session and does not retry the same
unchanged endpoint generation indefinitely. A later endpoint generation or a
changed supported-version set may be evaluated again.

## Independent schema negotiation

Bootstrap selects the SFP wire version first. Other versioned data remains
independent:

| Contract | Compatibility behavior |
| --- | --- |
| Endpoint descriptor | The Agent parses only a descriptor schema it recognizes. An unknown schema is not interpreted as schema `1`. |
| Provider manifest | After Bootstrap, the Agent offers supported manifest schema versions and the Provider returns the highest common version. No common schema produces `UNIMPLEMENTED`. |
| Operation and trigger declarations | Identifiers are exact, extensible strings. `@1` is part of the declared domain identifier; it is not SFP `1.0`. |

This separation allows the crate to add a new domain identifier or schema
version without pretending that every such addition is a new transport
protocol.

## What compatibility means

Compatibility has both a serialized and a semantic side.

### Serialized compatibility

Existing protobuf package names, service and method identities, field numbers,
and field types remain stable inside a versioned contract family. Protocol CI
compares protobuf changes with the target branch using Buf's `FILE`
compatibility policy. Rust types are generated from those sources at build
time and are never checked in, so they cannot drift from them.

### Semantic compatibility

A protobuf change can remain decodable while still changing the StateForge
contract. The following are also compatibility-sensitive:

- required presence and default meanings;
- accepted value ranges, identifiers, and message limits;
- canonical projections, fingerprints, and revisions;
- status-code and retry behavior;
- ordering, replay, retention, and terminal-state rules; and
- ownership of validation and live-state decisions.

Contract tests protect these semantics. A change that would make existing
conforming peers disagree cannot be introduced as a silent rewrite of the
same versioned contract.

## Choose the correct version boundary

| Change | Version boundary to review |
| --- | --- |
| Fix implementation behavior without changing the public contract | Crate revision or Provider implementation release |
| Add a new operation or trigger identifier under existing extensibility rules | The identifier version; not automatically the SFP wire version |
| Change the endpoint descriptor document incompatibly | Endpoint descriptor schema |
| Change the Provider declaration shape incompatibly | Manifest schema |
| Change a procedure's RPC shape or semantics incompatibly | Versioned procedure package and SFP wire compatibility |
| Improve prose without changing behavior | Documentation release only |

Adding a field or relaxing a rule may be serialized-compatible, but it still
requires semantic review. The contract version is determined by observable
peer behavior, not only by whether protobuf can decode the bytes.

## Runtime obligations

| Runtime | Required behavior |
| --- | --- |
| Agent | Offer only fully implemented wire versions, validate the selected version, bind it to the current session, and renegotiate after reconnection. |
| Provider | Support only fully implemented versions, select the highest common version, return `UNIMPLEMENTED` when none exists, and keep the selection fixed for the session. |
| Both peers | Import the exact versioned Protocol constants and validators instead of copying service names, limits, parsers, or validation rules. |

Neither peer determines compatibility by comparing crate versions or revisions,
Agent software versions, or Provider implementation versions.

## How compatibility is verified

The repository uses complementary checks because no single tool covers every
compatibility boundary:

| Check | Protects |
| --- | --- |
| Buf lint, format, and `FILE` compatibility | Protobuf source structure and serialized API compatibility |
| Rust contract tests | Semantic validation, limits, errors, canonicalization, and state rules, run against the shared fixtures |
| Minimum Rust version build | Downstream crates on the supported toolchain can build the crate |

## Consuming a crate revision

The crate is not published to a registry and its version stays `0.1.0` during
the MVP, so the version number does not distinguish revisions. Consumers pin
the exact reviewed commit:

```toml
[dependencies]
stateforge-protocol = { git = "https://github.com/stateforge-org/stateforge-protocol", rev = "<commit>" }
```

The crate builds from source on every platform that Cargo and the vendored
`protoc` support, and needs no Python or system `protoc`. It re-exports
`prost`, `tonic`, `pbjson_types`, and `uuid`, whose types appear in its API;
use those re-exports rather than separately declared versions. Moving to a new
revision is a dependency change reviewed like any other, and the Agent and
Provider may pin different revisions as long as they share the negotiated
wire and schema versions.

## Related references

- [Handshake and version negotiation](../bootstrap.md): Follow the exact request, selection, response, and failure behavior.
- [Provider manifest exchange](../procedures/provider-manifest.md): See independent manifest-schema negotiation and declaration versions.
