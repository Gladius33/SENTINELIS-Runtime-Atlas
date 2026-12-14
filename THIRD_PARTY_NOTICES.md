# Third-party notices and distribution scope

This source package includes SENTINELIS Runtime Atlas code and the integrated [Deadline Inspector](modules/deadline-inspector/) module. Keep that module's [Apache-2.0 license](modules/deadline-inspector/LICENSE), [NOTICE](modules/deadline-inspector/NOTICE), [upstream record](modules/deadline-inspector/UPSTREAM.json) and [third-party notices](modules/deadline-inspector/THIRD_PARTY_NOTICES.md) with the source. Its historical standalone instructions describe the upstream project. For the unified tree, use [the dependency review script](scripts/dependency_review.py) and the [host checks](scripts/qualify_host.sh).

Cargo and npm fetch external packages separately. The [workspace lock](Cargo.lock), [module lock](modules/deadline-inspector/Cargo.lock) and [Studio lock](studio/package-lock.json) identify versions and integrity values. The project license covers the authors' contributions. Each dependency keeps its own terms.

| Component family | Distribution considerations |
| --- | --- |
| Rust libraries and procedural macros | Preserve applicable copyright, license and disclaimer text. Respect the selected alternative for dual-licensed packages. The Unicode data license in unicode-ident applies in addition to the selected code license. |
| Dalek cryptography and subtle | Preserve their BSD notices and disclaimers and observe their non-endorsement clauses. Check the derive crate separately. |
| Studio libraries and build tools | React, Vite, TypeScript, Playwright, bundler packages and transitive dependencies retain their individual terms. Check bundled subcomponents and applicable notices before distributing a compiled site, tool binary or browser. |
| QNX products and other tools | Obtain QNX SDP, target software and any images separately under their own terms. No QNX product, emulator, browser, firmware, dependency cache or third-party binary is supplied here. |

Before redistributing compiled artifacts, inspect the exact contents and include all required licenses, attribution, modification notices and disclaimers. The dependency inventory records package metadata. It cannot determine which code is present in a particular binary.

Product names in the documentation and simulated equipment examples identify their respective owners' products. No trademark license or endorsement is implied. The project is independent of QNX and BlackBerry.
