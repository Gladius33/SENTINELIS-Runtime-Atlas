# Runtime Atlas architecture

The [Studio launcher](../scripts/launch_studio.sh) builds a Rust executable and a React application. A [Python HTTP service](../scripts/studio_server.py) serves the UI on loopback. A local fixture is enough to explore a conveyor, inspect timing and simulate budgets.

| Layer | Input and output | Scope |
|---|---|---|
| [Discovery](G02-DISCOVERY.md) | The collector and Python importer turn bounded target observations into a versioned inventory. | The operator authorizes guest access. Process visibility can be partial. |
| [Topology](G03-TOPOLOGY.md) | The Rust core validates inventory and projects nodes, relations and source references. | A process ID belongs to one snapshot. Declarations and observations remain distinct. |
| [Workflows](G04-SUBJECT-ENGINE.md) | A task can have different results for each subject. The simulator tracks attempts and dependencies. | Virtual time and modeled outcomes stay on the host. |
| [Deadline Inspector](DEADLINE-INSPECTOR.md) | The local workbench links timing events to equipment IDs and exports traces and reports. | Missing correlation or incompatible clocks limit attribution. |
| [Policy](G05-LANGUAGE-POLICY.md) and [verification](G07-VERIFICATION.md) | The compiler produces review fragments. The host checks a bounded model of the runtime. | Only an administrator can integrate the fragment into an approved QNX system policy. |
| [Runtime](G06-RUNTIME.md) | A C adapter supplies QNX channel identity and monotonic time to the Rust state machine. The Guard reserves a shared budget before dispatch. | The isolated target runs independently of Studio. An uncertain outcome requires reconciliation. The actuator is a simulated counter. |
| [Evidence](G08-EVIDENCE-DEPLOYMENT.md) | Offline tools bind files to digests, signatures and a separate trust key. | Authenticating bytes cannot establish the truth of a measurement. |

See the [QNX lab results](G09-QUALIFICATION.md) for observed behavior and limits. Physical integration, safety assessment and timing guarantees require separate work on the intended system.
