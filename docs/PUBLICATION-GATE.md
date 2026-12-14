# Source distribution and evidence

Sébastien TOUILLEUX licenses the original Runtime Atlas contributions under [Apache-2.0](../LICENSE). Keep the [attributions](../NOTICE), [third-party notices](../THIRD_PARTY_NOTICES.md) and the original Deadline Inspector notices with the source. The [project origins](../README.md#authorship-and-origins) describe earlier work and the integration completed during the contest.

The [QNX 8 lab results](G09-QUALIFICATION.md) describe measured behavior in a disposable guest. The public examples include [selected IPC records](../modules/deadline-inspector/fixtures/traceprinter/qnx8-ipc-excerpts-provenance.md) and [synthetic conveyor data](../examples/conveyor.synthetic.json). Full target captures, trust material, SDK files and system images stay outside the distribution.

Keep local reports and signing keys outside the clone. The optional source packaging test checks deterministic reproduction from a clean Git tree. Its output is for local review. Host tests and package checks cannot authorize installation or operation on a target.
