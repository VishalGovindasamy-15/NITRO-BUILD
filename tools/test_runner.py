"""Discover tests independently, execute all, and retain IDs including skips/errors."""
import argparse
import json
import os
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
    parser.add_argument("--through", default="PLAN")
    parser.add_argument("--artifacts")
    args = parser.parse_args()
    if args.artifacts:
        os.environ["NITRO_EVIDENCE_DIR"] = args.artifacts
    from tools import plan
    execution = plan.load_plan(ROOT)
    expected = plan.expected_tests(execution, args.through)
    suite = unittest.defaultTestLoader.discover(str(ROOT / "tests"), top_level_dir=str(ROOT))
    available = list(flatten(suite))
    all_discovered = [test.id() for test in available]
    registered = [test for step in execution["checkpoints"] if step["implemented"] for test in step["expected_tests"]]
    registry_valid = len(all_discovered) == len(registered) and set(all_discovered) == set(registered)
    selected = [test for test in available if test.id() in expected]
    discovered = [test.id() for test in selected]
    result = unittest.TextTestRunner(verbosity=2, resultclass=Result).run(unittest.TestSuite(selected))
    data = {"expected": expected, "discovered": discovered, "executed": result.executed_ids,
            "failed": [test.id() for test, _ in result.failures + result.errors] + [test.id() for test in result.unexpectedSuccesses],
            "skipped": [test.id() for test, _ in result.skipped],
            "xfail": [test.id() for test, _ in result.expectedFailures]}
    from pathlib import Path
    atomic_json(Path(args.output), data)
    valid = registry_valid and bool(discovered) and len(discovered) == len(expected) and set(discovered) == set(expected)
    return 0 if valid and result.wasSuccessful() and not any(data[k] for k in ("failed", "skipped", "xfail")) else 1


if __name__ == "__main__":
    sys.exit(main())
