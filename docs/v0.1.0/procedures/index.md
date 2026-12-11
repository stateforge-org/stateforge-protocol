# SFP procedure map

SFP procedures form four lifecycle phases. Establish one trusted session,
determine what the Provider can accept, exchange work over two independent
paths, and reconcile retained state after a disconnect.

## 01 / Connect

Turn one generation-specific endpoint into a negotiated session with an
accepted declaration surface.

| Step | Procedure | Direction | Purpose |
| --- | --- | --- | --- |
| 01 | [Endpoint discovery](endpoint-discovery.md) | Filesystem + channel | Validate one atomic descriptor and open a provisional channel to that exact endpoint generation. |
| 02 | [Handshake and version negotiation](../bootstrap.md) | Agent → Provider | Confirm endpoint identity, select one wire version, and issue a fresh fenced session. |
| 03 | [Provider manifest exchange](provider-manifest.md) | Agent → Provider | Accept the Provider's operations, triggers, schemas, requirements, and configuration declaration. |

## 02 / Qualify

Combine process-wide availability with operation-specific evidence from the
current runtime.

| Step | Procedure | Direction | Purpose |
| --- | --- | --- | --- |
| 04 | [Health and availability](health.md) | Health watch | Watch process-wide health while the Agent derives whether new operation admission is allowed. |
| 05 | [Capability assessment](capability-assessment.md) | Agent → Provider | Evaluate requested operations against current runtime evidence without executing them. |

## 03 / Exchange

Operations and triggers use independent directions after the session is
established and the Provider is eligible.

| Step | Procedure | Direction | Purpose |
| --- | --- | --- | --- |
| 06 | [Operation admission](operation-admission.md) | Agent → Provider | Record an immutable admission before dispatch and resolve duplicate identities without executing twice. |
| 07 | [Progress, results, and cancellation](progress-results-cancellation.md) | Bidirectional | Stream operation snapshots and request cooperative cancellation without creating new work. |
| 08 | [Trigger publication](triggers.md) | Provider → Agent | Publish declared events and receive one terminal acknowledgement for each publication. |

Steps 06 and 07 form the Agent-initiated operation path; step 08 is the
Provider-initiated trigger path.

## 04 / Recover

Replace lost transport state without guessing whether already admitted work
stopped.

| Step | Procedure | Direction | Purpose |
| --- | --- | --- | --- |
| 09 | [Disconnection and recovery](disconnection-recovery.md) | New fenced session | Fence stale traffic, establish a new session, and reconcile retained operation and trigger state. |
