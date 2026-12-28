"""Validate and summarize the 100 paired measurements from compare.rs."""
import csv
import math
import statistics
import sys
from collections import defaultdict
from pathlib import Path

OVERHEAD = {"AES-256-GCM": 28, "cascade-v1": 105}
SIZES = {32: "32 B", 1024: "1 KiB", 4096: "4 KiB", 1048576: "1 MiB"}
FIELDS = ["algorithm", "payload_bytes", "aad_bytes", "iteration", "order",
          "wire_bytes", "seal_ns", "open_ns"]
COUNT = 100


def check(valid, message):
    if not valid:
        raise ValueError(message)


def read(path):
    """Require one successful sample per algorithm, payload and trial."""
    samples = defaultdict(dict)
    with Path(path).open(newline="", encoding="utf-8") as data:
        reader = csv.DictReader(data)
        check(reader.fieldnames == FIELDS, "unexpected CSV header")
        for row in reader:
            check(None not in row, "unexpected field")
            alg = row["algorithm"]
            size, aad, trial, order, wire, enc, dec = (
                int(row[field]) for field in FIELDS[1:]
            )
            check(alg in OVERHEAD and size in SIZES, "unexpected comparison")
            check(aad == 32 and wire == size + OVERHEAD[alg], "unexpected sizes")
            check(1 <= trial <= COUNT and enc > 0 and dec > 0, "invalid measurement")
            first = "AES-256-GCM" if trial % 2 else "cascade-v1"
            check(order == (1 if alg == first else 2), "wrong trial order")
            group = samples[size, alg]
            check(trial not in group, "duplicate measurement")
            group[trial] = (enc, dec)
    for size in SIZES:
        for alg in OVERHEAD:
            check(len(samples[size, alg]) == COUNT, "incomplete measurements")
    return samples


def stats(measurements):
    result = {}
    for name, values in zip(("seal", "open"), zip(*measurements.values())):
        ordered = sorted(values)
        result[name] = {
            "median_us": statistics.median(ordered) / 1000,
            "mean_us": statistics.mean(ordered) / 1000,
            "p95_us": ordered[math.ceil(0.95 * len(ordered)) - 1] / 1000,
            "total_ms": sum(ordered) / 1_000_000,
        }
    return result


def main(path):
    data = read(path)
    print("All 800 round trips verified by the harness. Times in microseconds.")
    print("Payload    Algorithm      Direction   Median        Mean         P95    100 total (ms)")
    for size, label in SIZES.items():
        for alg in OVERHEAD:
            group = stats(data[size, alg])
            for op, v in group.items():
                print(f"{label:<10} {alg:<14} {op:<8} {v['median_us']:10.3f} "
                      f"{v['mean_us']:11.3f} {v['p95_us']:11.3f} {v['total_ms']:15.3f}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python3 examples/summarize.py timings.csv")
    main(sys.argv[1])
