# Handshake and version negotiation

Bootstrap turns a provisional local gRPC channel into a fenced SFP session.
The Agent confirms that it reached the endpoint discovered on disk, both peers
select one SFP wire version, and the Provider issues the runtime and session
identifiers required by subsequent procedures.

The StateForge Agent is the gRPC client. The Provider runtime is the gRPC
server. Bootstrap is the first RPC on the shared local channel and no later
SFP procedure may use that channel until the handshake succeeds.

## Bootstrap at a glance

The Agent begins with an expected endpoint identity from discovery. Bootstrap
turns that expectation and a provisional channel into one negotiated, fenced
session.

## Interactive walkthrough

> **Bootstrap sequence**
>
> ```mermaid
> sequenceDiagram
>     participant Provider as Provider Process
>     participant Agent as StateForge Agent
>     Note over Provider,Agent: Validated endpoint descriptor<br/>Provisional local gRPC channel ready
>     Agent->>Agent: Build request
>     Note over Provider,Agent: Agent runtime ID and software version<br/>Expected Provider instance and endpoint generation<br/>Explicit supported SFP versions
>     Agent->>Provider: Bootstrap.Handshake(request)
>     Provider->>Provider: Validate request
>     Provider->>Provider: Confirm identity fence
>     Provider->>Provider: Intersect versions
>     alt No mutually supported SFP version
>         Provider-->>Agent: UNIMPLEMENTED
>         Agent->>Agent: Mark generation incompatible
>         Note over Provider,Agent: Retry only after the endpoint generation<br/>or supported versions change
>     else Compatible SFP version
>         Provider->>Provider: Select highest mutual version
>         Provider->>Provider: Issue fresh session ID
>         Provider-->>Agent: HandshakeResponse
>         Note over Provider,Agent: Provider instance and runtime ID<br/>Confirmed endpoint generation<br/>Selected SFP version and fresh session ID
>         Agent->>Agent: Validate response fences
>         Agent->>Agent: Bind negotiated session
>         Note over Provider,Agent: Handshake succeeded<br/>Continue to Provider Manifest Exchange
>     end
> ```

## Who implements Bootstrap

Most Provider developers do not implement this RPC directly. A StateForge
Provider runtime registers the service, validates the request, negotiates the
version, and manages session identifiers for them.

Use the `stateforge-protocol` crate directly when building:

- the StateForge Agent or another conforming SFP client;
- a Provider runtime;
- conformance tooling that exercises the wire contract.

The crate supplies generated messages and gRPC interfaces plus canonical
constants and context-independent validators. It deliberately does not supply
Agent discovery policy, Provider lifecycle state, retry policy, or session
persistence.

## Implementing Bootstrap in Rust

Add the crate as a dependency:

```toml
[dependencies]
stateforge-protocol = { git = "https://github.com/stateforge-org/stateforge-protocol" }
```

### Rust API surface

| Purpose | Rust API |
| --- | --- |
| Request and response messages | `sfp::bootstrap::v1::HandshakeRequest` and `HandshakeResponse` |
| gRPC client | `sfp::bootstrap::v1::bootstrap_service_client::BootstrapServiceClient` |
| gRPC server trait and wrapper | `sfp::bootstrap::v1::bootstrap_service_server::{BootstrapService, BootstrapServiceServer}` |
| Service identity and procedure limits | `sfp::bootstrap::v1::contract` |
| Context-independent semantic validation | `sfp::bootstrap::v1::validation` |
| Aggregate shared-endpoint ceilings | `sfp::shared_endpoint` |

### Contract sources

| Source | Responsibility |
| --- | --- |
| [`bootstrap.proto`](../../proto/stateforge_protocol/sfp/bootstrap/v1/bootstrap.proto) | Owns the messages and the `Handshake` RPC. |
| [`contract.rs`](../../src/sfp/bootstrap/v1/contract.rs) | Owns the serialized request and response limits and the session-ID length limit. |
| [`validation.rs`](../../src/sfp/bootstrap/v1/validation.rs) | Validates complete Handshake requests, responses, and wire versions, then returns canonical typed values for runtime comparisons. |

Generated protobuf types do not enforce the StateForge semantic contract by
themselves. Call the validators explicitly, and enforce serialized byte limits
at each RPC boundary.

### Validating an exchange

An Agent validates its own request before sending it, validates the response,
and only then compares the response with the endpoint and versions it
actually offered:

```rust
use stateforge_protocol::sfp::bootstrap::v1::validation::{
    validate_handshake_request, validate_handshake_response,
};

let offered = validate_handshake_request(&request)?;
let accepted = validate_handshake_response(&response)?;
if accepted.provider_instance_id != offered.expected_provider_instance_id
    || accepted.endpoint_generation != offered.expected_endpoint_generation
    || !offered.supported_sfp_versions.contains(&accepted.selected_sfp_version)
{
    // The peer is not the endpoint the Agent discovered: reject the session.
}
```

A Provider validates the request the same way, then checks it against facts
only the live process knows: the instance and generation it serves, the
versions its runtime supports, and whether it is stopping.

A production Provider serves every supported SFP service on one transport.
The ceilings in `sfp::shared_endpoint` let that transport carry the largest
valid request and response, while each service still enforces its narrower
procedure limit.

### Validation order and ownership

| Order | Check | Owner | Why it is not owned elsewhere |
| ---: | --- | --- | --- |
| 1 | Configure aggregate gRPC send and receive ceilings | Both runtimes, using `shared_endpoint` | The shared channel carries every SFP procedure, not only Bootstrap. |
| 2 | Enforce the serialized Bootstrap request or response limit | The sender before sending and the receiver before accepting | Generated protobuf messages and gRPC transport ceilings do not enforce the narrower procedure limit. |
| 3 | Validate message presence, canonical UUIDs, generation range, version shape and uniqueness, and session-ID shape | `stateforge-protocol` through `validation` | Independent implementations must make the same decision from the same message. |
| 4 | Compare the request with the live Provider instance and generation | Provider runtime | Only the serving process knows which endpoint is live now. |
| 5 | Intersect supported versions, check stopping state, and issue a fresh session ID | Provider runtime | These decisions depend on runtime support and installation history. |
| 6 | Validate the constructed response before returning it | Provider runtime using `validation` | A malformed Provider response is an internal contract violation. |
| 7 | Compare the response with the descriptor, request, and offered versions | Agent runtime | Only the Agent owns the discovery observation and request context used for this call. |
| 8 | Bind or reject the session and apply reconnect policy | Agent runtime | Session lifecycle and retry state are local coordination policy. |

Protocol validators return canonical typed values such as `Uuid` and
`ProtocolVersion`. Runtime implementations should use those values
for contextual comparisons instead of parsing the same fields again.

## Procedure

SFP exposes the unary method
`/stateforge.sfp.bootstrap.v1.BootstrapService/Handshake`. It runs on the local
channel established from a validated endpoint descriptor.

1. The Agent creates a fresh runtime identity for its current process and
   copies the expected Provider instance and endpoint generation from the
   descriptor.
2. The Agent offers every SFP `major.minor` wire version it supports.
3. The Provider validates the request and confirms that the expected instance
   and generation identify the endpoint it is serving.
4. The Provider selects the highest version supported by both peers and creates
   a fresh session identifier.
5. The Agent validates the response against its request and descriptor, then
   binds the channel to the Provider instance, endpoint generation, Provider
   runtime, selected version, and session.

Only after all five steps succeed may the Agent continue to Provider Manifest
Exchange. A successful handshake does not by itself establish a valid manifest,
Provider availability, capability support, or authorization to run operations.

## Request and response

**Field reference**

| Message | Field | Meaning |
| --- | --- | --- |
| Request | `agent_runtime.runtime_id` | Canonical lowercase UUIDv4 for the current Agent process. It is not a durable Control Plane Agent identity. |
| Request | `agent_runtime.software_version` | Nonempty version of the running Agent software. |
| Request | `expected_provider_instance_id` | Canonical lowercase UUIDv4 copied from the validated endpoint descriptor. It identifies the Provider installation. |
| Request | `expected_endpoint_generation` | Positive generation copied from the descriptor. It fences endpoint replacement. |
| Request | `supported_sfp_versions` | Nonempty, duplicate-free list of supported `major.minor` wire versions. Offer order conveys no preference. |
| Response | `provider_instance_id` | Confirmation of the requested Provider installation. |
| Response | `endpoint_generation` | Confirmation of the requested endpoint generation. |
| Response | `selected_sfp_version` | Highest version supported by both peers. It must be one the Agent offered. |
| Response | `provider_runtime_id` | Canonical lowercase UUIDv4 for the current Provider process. |
| Response | `session_id` | Opaque identifier issued for this successful handshake and copied unchanged into session-bound procedures. |

**Example request**

```json
{
  "agentRuntime": {
    "runtimeId": "d81855f6-79ac-4b49-9f1a-c9f0985e7c58",
    "softwareVersion": "0.1.0"
  },
  "expectedProviderInstanceId": "7f7db7d8-68b4-4f71-9769-065b5c4f941c",
  "expectedEndpointGeneration": "4",
  "supportedSfpVersions": [
    {
      "major": 1,
      "minor": 0
    }
  ]
}
```

- `runtimeId`: Identifies this Agent process, not a durable Control Plane identity.
- `expectedProviderInstanceId`: Carries the installation fence observed during endpoint discovery;
  `expectedEndpointGeneration` completes that fence.

**Example response**

```json
{
  "providerInstanceId": "7f7db7d8-68b4-4f71-9769-065b5c4f941c",
  "endpointGeneration": "4",
  "selectedSfpVersion": {
    "major": 1,
    "minor": 0
  },
  "providerRuntimeId": "68d818de-3671-471d-a0ba-044cf60e2c8e",
  "sessionId": "session-A"
}
```

- `providerInstanceId`: Echoes the installation fence the Agent requested; the endpoint
  generation must also match.
- `providerRuntimeId`: Identifies the currently running Provider process.
- `sessionId`: Fences every later session-bound procedure on this connection.

SFP wire versions contain only unsigned-integer `major` and `minor` components.
The major version is positive and the minor version may be zero. Patch versions
belong to software packages and are deliberately not part of wire negotiation.

## Identity and session fencing

The identifiers serve different purposes and must not be substituted for one
another:

- `provider_instance_id` remains stable for one Provider installation.
- `endpoint_generation` changes when that installation publishes a replacement
  endpoint.
- `provider_runtime_id` identifies the currently executing Provider process.
- `session_id` identifies the negotiated context created by one successful
  handshake.

Every successful handshake creates a session ID that the Provider installation
has not issued before, including after endpoint replacement or process restart.
The value is opaque: consumers preserve its exact case and contents and do not
parse, normalize, or assume it is a UUID. Unrelated Provider installations may
use the same value because session bindings also include the Provider instance.

The context-independent response validator can verify the shape and length of
a session ID, but only the Provider runtime can enforce freshness against IDs it
previously issued. Likewise, only the Agent can confirm that the response
identity, generation, and selected version match the descriptor and request
used for that call.

## Contract ownership and limits

The protobuf source defines the service and message shape. The versioned
`sfp::bootstrap::v1::contract` module owns the byte limits, while the adjacent
`validation` module owns context-independent request and response validation.

| Resource | Limit |
| --- | ---: |
| Serialized request | 64 KiB |
| Serialized response | 8 KiB |
| Session ID | 255 Unicode code points |

The request and response limits apply to serialized protobuf bytes at the RPC
boundary. Procedure-specific checks remain required even when the shared gRPC
channel accepts a larger message for another SFP procedure.

The canonical validators require:

- canonical lowercase UUIDv4 Agent runtime, Provider instance, and Provider
  runtime identities;
- an allocated endpoint generation;
- a nonempty Agent software version;
- at least one unique valid SFP wire version; and
- a nonempty session ID within the code-point limit.

Generated protobuf bindings do not run these validators automatically.

## Outcomes and recovery

| Outcome | gRPC status or local result | Required behavior |
| --- | --- | --- |
| Malformed request or invalid field semantics | `INVALID_ARGUMENT` | Correct the request. Do not treat default or malformed values as wildcards. |
| Serialized request or response exceeds its procedure limit | `RESOURCE_EXHAUSTED` | Reject the message before accepting the session. |
| Requested Provider instance or endpoint generation does not identify the serving endpoint | `FAILED_PRECONDITION` | Revalidate discovery and connect to the current endpoint before trying again. |
| No mutually supported SFP wire version | `UNIMPLEMENTED` | Mark that endpoint generation protocol-incompatible. Do not retry it indefinitely without a change. |
| Provider endpoint is stopping before it can create a session | `UNAVAILABLE` | Treat the attempt as transient and follow bounded reconnect policy. |
| Provider constructs an invalid response | `INTERNAL` | Reject the session; the Provider has violated its own contract. |
| Response identity or generation differs from the descriptor, or the selected version was not offered | Local protocol failure | Reject the response and do not bind the channel. |

Transport loss, Provider restart, endpoint-generation change, or channel
replacement requires a new handshake and a fresh session. Late messages from a
superseded session remain stale even if the Provider instance is unchanged.
