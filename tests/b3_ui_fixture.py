"""Generate twenty synthetic cases with Python expectations for the browser CI."""
import json
from test_b3_oracle import oracle, trace


def fixture():
    samples = []
    for pair in range(1, 11):
        for index, mode in enumerate(oracle.MODES):
            value = trace(mode)
            serial = 2 * pair + index
            value["run_id"] = f"{mode}-{serial}"
            value["clock_domain"] = f"monotonic-{serial}"
            for stage in value["stages"]:
                stage["clock_domain"] = value["clock_domain"]
            # Vary the last duration by sub-millisecond offsets to exercise
            # rounding, median selection and equality of the integer reports.
            value["stages"][-1]["finished_ns"] += pair * 100_123
            report = oracle.analyze(value, mode)
            # The oracle validates the native schema on a mock in memory.
            # Only synthetic identities may leave the test generator.
            value["origin"] = report["origin"] = "synthetic"
            value["run_id"] = report["run_id"] = f"fixture-{serial}"
            samples.append(dict(file=f"{pair:02d}-{mode}.json", mode=mode,
                                trace=value, report=report))
    statistics = oracle.statistics(samples)
    for sample in samples:
        sample["capture"] = sample["file"] == statistics[sample["mode"]]["representative"]
    return samples


if __name__ == "__main__":
    print(json.dumps(fixture()))
