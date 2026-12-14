# Third-party software, provenance and trademarks

Deadline Inspector is an **independent open-source host-analysis project**.
Its original source is provided under **Apache-2.0** (see `LICENSE`).

## Rust dependency registry

The checked-in `Cargo.lock` pins source versions and registry checksums.
The workspace currently uses the following externally published crates:

- `serde`, `serde_core`, `serde_derive`, `serde_json`
- `itoa`, `memchr` (**Unlicense OR MIT**), `zmij`
- `proc-macro2`, `quote`, `syn`, `unicode-ident`

These packages retain their own licenses. **Their actual SPDX package
metadata is checked in CI** using `cargo metadata --locked --format-version 1`
and `scripts/check_cargo_licenses.py`. They are not re-licensed by this
project. See each package's Cargo metadata and source for the legal text
and attribution requirements applicable to redistributed binaries.

## Tools and systems not redistributed here

- QNX SDP **8.0**, QNX kernel, QNX headers, `tracelogger`, `traceprinter`,
  QNX images and runtime: separately licensed QNX products; **none is
  bundled** with this source project or the public demo archive.
- QEMU/KVM: external virtualization software, not included in the repository.
- Rust/Cargo, Python 3, Node.js: developer-installed toolchains, not bundled.
- Eclipse Mosquitto: **not ported or bundled**; only discussed as a possible
  future optional benchmark, not part of the submitted demonstration.

The curated public real QNX text excerpts are limited samples made for this
project, not a QNX SDK or runtime distribution. Original complete .kev
captures, machine images and host authentication secrets remain private.

The QNX name and related trademarks belong to their respective owners.
This project has no affiliation, sponsorship or endorsement by QNX.