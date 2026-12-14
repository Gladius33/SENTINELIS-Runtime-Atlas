# Follow a timing event across Studio

Load [the fictional conveyor](../examples/conveyor.synthetic.json). The industrial map groups declared equipment. Switch to the technical graph for individual processes and sockets when a collected inventory includes them. An observed process can belong to a declared machine without proving a physical connection.

Open **Deadline Inspector** and select **Open timing workbench**, then **End-to-end timing**. Choose **Synthetic sensor delay**. Use **Show on map** on the controller. Check the stage ID, event and first observed delay. **Return to trace** restores the event view. **Clear timing overlay** leaves the trace available.

Try **Different clocks**. An indeterminate result means the observations cannot establish a comparable duration. Keep the two exports together. Check the SHA-256 of the trace against the report as shown in the [conveyor codelab](codelab/conveyor.md). A digest binds the report to bytes. It cannot establish the origin of those bytes.

Before replacing an inventory, export your declarations. A workflow simulation, a timing trace and a security policy each answer a different question. A timing overlay grants no permissions.

## Check the inventory digest

Choose **Export inventory** and run `sha256sum aegis-inventory.json` in the download directory. Compare the digest with the source reference in **Export subject draft**. The [serializer](../studio/src/snapshot.mjs) writes compact UTF-8 JSON with fixed field order, preserving array order and omitting a trailing newline. This matches the Rust snapshot representation. Whitespace in an imported JSON file can change its file digest without changing the normalized inventory. In contrast, the timing report hashes the exact exported trace bytes.
