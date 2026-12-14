# Sector threat models — design baseline
Authorized lab only. Assume application process may be malicious; kernel, hypervisor, reference authority and enforcement trusted. Sensor data may be stale or unavailable. Collector output not independently trusted. Kernel compromise, physical tamper, firmware and hardware side channels outside MVP.

| Sector | Assets | Threats | Controls/tests |
|---|---|---|---|
| Robotics/industrial | recipes, motion, shared resources | cumulative dangerous actions, stale sensors, compromised controller | per-subject/shared budget, independent observation, no bypass, bounded queues |
| Medical | alarms, authorized settings, confidentiality | stale measurement, settings abuse, delay, exposure | nonclinical simulator, reject unknown data, privacy, alarm path |
| Mobility | ECU boundaries, update, telemetry | replay, spoofing, overload, cross-domain access | actor authentication, freshness, QNX channel restrictions, load tests |
| Low-level | driver privilege, memory, DMA | faulty driver, oversized messages, exhaustion | abilities, bounds, isolation; no DMA assurance without hardware |
| Tooling | policy/build provenance | tampering, broad privileges, unsafe scripts | pinned deps, diff, approval, SBOM, schema validation |
| Ports | semantic compatibility | ABI/permission mismatch, race | differential tests, actual QNX smoke test |

STRIDE for trust boundaries; TARA/ISO SAE 21434 and UN R155 for automotive context; IEC 62443/NIST SP 800-82 for industrial; FDA medical cybersecurity guidance, ISO 14971 and IEC 81001-5-1 for medical context. No conformity claim. Link safety hazards to security threats. Test compromised authorized actor, replay, stale observation, conflict, lost acknowledgement, restart, logging pressure and CPU load. No live patient/vehicle/plant.
References: https://csrc.nist.gov/pubs/sp/800/82/r3/final ; https://www.fda.gov/medical-devices/digital-health-center-excellence/cybersecurity ; https://qnx.com/developers/docs/8.0/com.qnx.doc.neutrino.utilities/topic/p/pidin.html
