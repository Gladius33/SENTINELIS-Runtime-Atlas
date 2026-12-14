# G02 lab acceptance (authorized QNX 8 guest)
1. Confirm SSH host key out of band and authorized lab account. Do not disable host-key verification.
2. On Linux run from repo root:
```sh
 # Set QNX_SSH_TARGET, QNX_SSH_PORT and QNX_SSH_KEY for your authorized lab.
cargo build -p aegis-core
mkdir -p captures
python3 scripts/discover.py "$QNX_SSH_TARGET" --port "$QNX_SSH_PORT" --identity "$QNX_SSH_KEY" --profile quick --timeout 60 --output captures/g02-quick.json
python3 scripts/discover.py "$QNX_SSH_TARGET" --port "$QNX_SSH_PORT" --identity "$QNX_SSH_KEY" --profile standard --timeout 120 --output captures/g02-standard.json
cargo run -p aegis-core -- validate-inventory captures/g02-quick.json
cargo run -p aegis-core -- validate-inventory captures/g02-standard.json
sh scripts/launch_studio.sh
```
3. Open http://127.0.0.1:8787. Enter same connection and quick profile, discover, compare process names with guest pidin. Repeat standard; report unavailable probes rather than inventing relations. Verify offline import works.
4. On this disposable guest only, review and approve a benign script `uname -r`. Check hash, exit code, output and one-time approval. If timeout is missing, expect refusal, not a bypass. Change script before approval and verify review disappears.
5. Test wrong port and untrusted host key using an isolated test target; no permanent SSH changes. Confirm clean failure.
6. Preserve redacted output, versions, timestamp and screenshots if approved. No patient data, real target credentials, SDK binaries or private keys. Mark real target acceptance only after actual run.

The synthetic CI browser test supplements but does not replace these real target checks.
