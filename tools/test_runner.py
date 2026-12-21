"""Discover tests independently, execute all, and retain IDs including skips/errors."""
import argparse
import json
import sys
import unittest

from tools.gate import ROOT, atomic_json, read_json


class Result(unittest.TextTestResult):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.executed_ids = []

    def startTest(self, test):
        self.executed_ids.append(test.id())
        super().startTest(test)


def flatten(suite):
    for item in suite:
        if isinstance(item, unittest.TestSuite):
            yield from flatten(item)
        else:
            yield item


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", required=True)
    args = parser.parse_args()
    expected = read_json(ROOT / "gates/manifest.json")["modules"][0]["expected_tests"]
    suite = unittest.defaultTestLoader.discover(str(ROOT / "tests"), top_level_dir=str(ROOT))
    discovered = [test.id() for test in flatten(suite)]
    result = unittest.TextTestRunner(verbosity=2, resultclass=Result).run(suite)
    data = {"expected": expected, "discovered": discovered, "executed": result.executed_ids,
            "failed": [test.id() for test, _ in result.failures + result.errors] + [test.id() for test in result.unexpectedSuccesses],
            "skipped": [test.id() for test, _ in result.skipped],
            "xfail": [test.id() for test, _ in result.expectedFailures]}
    from pathlib import Path
    atomic_json(Path(args.output), data)
    valid = bool(discovered) and len(discovered) == len(expected) and set(discovered) == set(expected)
    return 0 if valid and result.wasSuccessful() and not any(data[k] for k in ("failed", "skipped", "xfail")) else 1


if __name__ == "__main__":
    sys.exit(main())
