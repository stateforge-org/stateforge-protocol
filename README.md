<p align="center">
  <img src="https://avatars.githubusercontent.com/u/309498710?s=224&amp;v=4" width="112" alt="StateForge">
</p>

<h1 align="center">StateForge Protocol</h1>

<p align="center">
  The versioned local protocol connecting StateForge Agents and Providers.
</p>

<p align="center">
  <a href="https://github.com/stateforge-org/stateforge-protocol/actions/workflows/protocol-ci.yml"><img alt="Protocol CI" src="https://github.com/stateforge-org/stateforge-protocol/actions/workflows/protocol-ci.yml/badge.svg?branch=mvp%2Fimplementation"></a>
  <a href="https://github.com/stateforge-org/stateforge-protocol/blob/mvp/implementation/LICENSE"><img alt="Apache-2.0 license" src="https://img.shields.io/github/license/stateforge-org/stateforge-protocol"></a>
  <img alt="Rust 1.85 or newer" src="https://img.shields.io/badge/rust-1.85%2B-B7410E?logo=rust&logoColor=white">
  <img alt="Pre-alpha" src="https://img.shields.io/badge/status-pre--alpha-C46A0A">
</p>

<p align="center">
  <a href="https://stateforge.net">StateForge</a> ·
  <a href="docs/v0.1.0/index.md">Documentation</a> ·
  <a href="docs/v0.1.0/procedures/index.md">Procedure map</a>
</p>

StateForge Protocol (SFP) defines how a StateForge Agent discovers, qualifies,
and exchanges work with independently running Provider processes. It provides
versioned contracts for identity, session fencing, capabilities, operations,
triggers, and recovery.

> [!IMPORTANT]
> StateForge Protocol is in pre-alpha development. Wire contracts and the
> public Rust API may change before the first stable release.

## Protocol lifecycle

```mermaid
sequenceDiagram
    participant Provider as Provider process
    participant Directory as Discovery directory
    participant Agent as StateForge Agent

    Provider->>Directory: Publish endpoint descriptor
    Directory-->>Agent: Observe descriptor
    Agent->>Directory: Read and validate endpoint

    Agent->>Provider: Bootstrap.Handshake
    Provider-->>Agent: Negotiated version and fenced session

    Agent->>Provider: Manifest.GetManifest
    Provider-->>Agent: Operations, triggers, schemas, and requirements

    par Process readiness
        Agent->>Provider: Health.Watch
        Provider-->>Agent: Health status
    and Runtime support
        Agent->>Provider: AssessCapabilities
        Provider-->>Agent: Capability findings
    end

    Agent->>Provider: Admit and watch operations
    Provider-->>Agent: Lifecycle updates
    Provider->>Agent: Trigger publications
    Agent-->>Provider: Acknowledgements

    Note over Provider,Agent: Reconnect creates a new channel and fenced session
```

Endpoint discovery is a filesystem contract. Provider health uses the standard
`grpc.health.v1` service. Other RPC procedures use versioned StateForge
protobuf packages on the same channel.

## Rust crate

The `stateforge-protocol` crate is the single implementation of the protocol
contract:

- protobuf and gRPC types generated from `proto/` at build time;
- versioned limits, reason codes, and other contract constants;
- context-independent semantic validation, canonical JSON, and fingerprints;
  and
- validation of messages as typed values, and of embedded JSON Schemas
  against Draft 2020-12.

Add it as a git dependency pinned to a reviewed commit. The crate is not
published to a registry and stays at version `0.1.0` during the MVP, so the
commit identifies the release:

```toml
[dependencies]
stateforge-protocol = { git = "https://github.com/stateforge-org/stateforge-protocol", rev = "<commit>" }
```

It needs no Python and no system `protoc`. Use its re-exports of `prost`,
`tonic`, `pbjson_types`, and `uuid` instead of declaring those crates
separately. See
[Versioning and compatibility](docs/v0.1.0/reference/versioning-compatibility.md#consuming-a-crate-revision).

The `.proto` sources are authoritative for wire types. Generated Rust code is
never checked in. The shared conformance fixtures in `tests/fixtures/` drive
the Rust tests.

## Documentation

API documentation is generated with `cargo doc --no-deps --open`. Procedure
and reference prose lives in [`docs/v0.1.0`](docs/v0.1.0/index.md):

- [SFP procedure map](docs/v0.1.0/procedures/index.md)
- [Versioning and compatibility](docs/v0.1.0/reference/versioning-compatibility.md)
- [SFP status and error handling](docs/v0.1.0/reference/status-errors.md)
- [Security model and local trust boundary](docs/v0.1.0/reference/security-trust-boundary.md)
- [SFP terminology glossary](docs/v0.1.0/reference/glossary.md)
- [Runtime responsibility boundaries](docs/v0.1.0/reference/responsibility-boundaries.md)

## Development

Rust 1.85 or newer and Buf are required. Run the complete local verification
suite with:

```bash
buf lint
buf format --diff --exit-code
buf breaking --against '.git#branch=origin/mvp/implementation'
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
cargo test --doc --locked
cargo +1.85.0 test --all-targets --locked
cargo doc --no-deps --locked
```

## License

StateForge Protocol is licensed under the
[Apache License 2.0](LICENSE).
