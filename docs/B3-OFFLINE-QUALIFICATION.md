# B3 offline qualification

Use a clean checkout and your own authorized recordings. Leave the reviewed Studio build
and original campaign unchanged. These checks require no guest connection,
deployment or new measurements. Keep all input, scratch and output paths on
the verified private evidence volume outside Git. Set TMPDIR and the browser
profile storage accordingly. Use Python 3.11 or later and the locked Studio
dependencies. Run only after confirming the volume identity and availability.

## Compare the bundle with the original campaign

Use the previously recorded ZIP digest and the expected number of checksums.
This example targets the ten-pair campaign. Add --prefix only when the ZIP
has a verified enclosing directory. The command emits a private JSON report
to standard output. Never send that output to a public job or issue.

    python3 scripts/b3_archive.py "$CAMPAIGN" "$BUNDLE" --expected-count 50 \
      --archive-sha256 "$BUNDLE_SHA256"

The reader consumes each file through its ZIP CRC check and compares size
and SHA-256 with its original, without extraction. Review both difference
lists. Raw captures can include files outside the JSON bundle. A mismatch
requires investigation. Matching entries do not establish completeness.
Use the separate capture ledger and analyzer comparison below to check the
expected sequence and each raw input.

## Recalculate before opening Studio

Use an independently established probe digest and the original capture folder.
Choose a new private output file and an existing private parent.

```sh
umask 077
python3 scripts/b3_oracle.py "$CAMPAIGN" --binary-sha256 "$PROBE_SHA256" --output "$ORACLE"
```

The Python checker reads the checksum manifest, local probe, both binary
readbacks, capture ledger, stdout and stderr. It compares unique run and clock
identities, mode order, node order, correlation and original stdout bytes.
The scheduling offset is the first receipt minus expected release. Each later
gap is the receipt minus the preceding finish. Add the three durations and
all gaps to obtain the global time. Publication includes the first release
offset. The checker compares integer nanoseconds against the original reports.
A threshold is missed only when strictly exceeded. A different clock or
missing correlation must have no assigned stage or cause. For controls explicitly marked synthetic with a dedicated offline run ID,
the checker verifies the control digest and resolves its parent by the
original native digest in the control report. The two provenance labels
and one targeted field may differ. Controls retaining the original identity
are checked against the unique parent run. No input file is rewritten.
The checker also compares worker PID sets and expected listening ports at both endpoints.

Check the list of covered paths against the actual campaign. A digest list
does not authenticate itself. Review archive integrity, source revision,
compiler logs, executable format, guest identity, original summary and any
unexpected output independently. A measurement outside the expected pattern
must be retained. Inspect the error and start a new output file after review.
Never repair a source trace to obtain a desired outcome.

## Qualify the browser path

Use the verified inventory digest, a reviewed loopback Studio URL and a fresh
private output directory. Set B3_BROWSER to an isolated compatible executable
if needed. The test creates a fresh browser session.

```sh
node studio/tests/b3-browser.mjs "$STUDIO_URL" "$INVENTORY" "$INVENTORY_SHA256" \
  "$CAMPAIGN" "$ORACLE" "$NEW_OUTPUT"
```

Check the actual served assets separately against the candidate manifest.
The driver selects all twenty files and both offline controls. It checks
inventory ID matches, raw bytes, report fields and hashes, projection identity,
budgets, first observation, downstream context, presentation and return to
the trace. Each control follows a valid projection. The partial log records
individual successes. Only a completed run writes complete.json. Captures use
the actual sample closest to each group's median, breaking ties by filename.
The browser suite uses twenty synthetic traces with independent Python
expectations and two synthetic controls. It exercises the same UI driver
and checks the representative sample selection. No CI trace is native.

## Recheck saved UI files without reopening Studio

The driver closes its browser and rereads the inventory export, 22 log
records, 22 raw exports and 22 reports before writing complete.json. Six
screenshots cover trace and map for both selected samples plus the two
indeterminate map states. The index records their SHA-256 digests, the
oracle digest and the journal digest. Record the printed complete.json
digest separately in the private evidence manifest.

For a later read-only comparison use the same inputs and existing directory.
This mode requires Node and the test scripts. It does not launch a browser,
access the network or create files.

    node studio/tests/b3-browser.mjs --verify-only "$INVENTORY" "$INVENTORY_SHA256" \
      "$CAMPAIGN" "$ORACLE" "$NEW_OUTPUT"

Check the printed digest against the independent record. Recheck the
campaign and ZIP separately. File identity and PNG dimensions do not
establish visual correctness or provenance. Review the actual images,
served assets and private evidence before accepting the result. A missing
index or incomplete log cannot qualify the session.

The Python host test constructs a ten-pair mock, exercises both Python
commands and checks that all inputs remain unchanged. Its coverage list
and archive layout are artificial. The separate browser fixture rereads
all exports after closing its page and checks that a modified synthetic
report is detected.

The probe measures a single process with two helper threads and POSIX pipes
on one monotonic clock. The three application stages are simulated. Logical
IDs connect measurements to the map. No worker instrumentation, physical
actuation, kernel causality, worst-case bound or security enforcement follows
from this exercise. Keep release gates and evidence for the independent
security guest separate.
