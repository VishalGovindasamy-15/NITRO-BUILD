"""M00 acceptance regressions. Run through the registry-aware harness."""
import copy
import json
import tempfile
import unittest
import os
import shutil
import subprocess
from pathlib import Path

from tools import gate
from tools.verify_merge import REPOSITORY, validate_remote


class GateTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / "proof.txt").write_text("real fixture\n")
        self.result = {
            "expected": ["fixture.positive"], "executed": ["fixture.positive"],
            "failed": [], "skipped": [], "xfail": [], "exit_code": 0,
            "artifacts": {"proof.txt": gate.file_hash(self.root / "proof.txt")},
            "metrics": [{"name": "latency", "value": 1, "unit": "ms",
                         "quantile": "single", "threshold": 2, "comparator": "<=", "pass": True}],
        }

    def check(self, result=None):
        gate.validate_result(result or self.result, ["fixture.positive"], self.root)

    def test_positive_fixture(self):
        self.check()

    def test_deliberate_failure(self):
        self.result["failed"] = ["fixture.positive"]
        with self.assertRaises(gate.GateError):
            self.check()

    def test_skipped_check_rejected(self):
        self.result["skipped"] = ["fixture.positive"]
        with self.assertRaises(gate.GateError):
            self.check()

    def test_zero_tests_rejected(self):
        self.result["executed"] = []
        with self.assertRaises(gate.GateError):
            self.check()

    def test_missing_artifact_rejected(self):
        (self.root / "proof.txt").unlink()
        with self.assertRaises(gate.GateError):
            self.check()

    def test_stale_hash_rejected(self):
        (self.root / "proof.txt").write_text("changed")
        with self.assertRaises(gate.GateError):
            self.check()

    def test_m02_early_rejected(self):
        with self.assertRaises(gate.GateError):
            gate.precheck("M02", {"modules": [{"id": f"M{i:02}"} for i in range(28)]}, {})

    def test_xfail_rejected(self):
        self.result["xfail"] = ["fixture.positive"]
        with self.assertRaises(gate.GateError):
            self.check()

    def test_unexpected_test_rejected(self):
        self.result["executed"].append("extra")
        with self.assertRaises(gate.GateError):
            self.check()

    def test_duplicate_test_rejected(self):
        self.result["executed"] *= 2
        with self.assertRaises(gate.GateError):
            self.check()

    def test_threshold_failure_rejected(self):
        self.result["metrics"][0]["value"] = 3
        with self.assertRaises(gate.GateError):
            self.check()

    def test_nonfinite_metric_rejected(self):
        self.result["metrics"][0]["value"] = float("nan")
        with self.assertRaises(gate.GateError):
            self.check()

    def test_empty_artifacts_rejected(self):
        self.result["artifacts"] = {}
        with self.assertRaises(gate.GateError):
            self.check()

    def test_artifact_escape_rejected(self):
        self.result["artifacts"] = {"../escape": "a" * 64}
        with self.assertRaises(gate.GateError):
            self.check()

    def test_symlink_rejected(self):
        (self.root / "alias").symlink_to(self.root / "proof.txt")
        self.result["artifacts"] = {"alias": gate.file_hash(self.root / "proof.txt")}
        with self.assertRaises(gate.GateError):
            self.check()

    def test_nonzero_exit_rejected(self):
        self.result["exit_code"] = 1
        with self.assertRaises(gate.GateError):
            self.check()

    def test_timeout_recorded(self):
        result = gate.run_command([gate.sys.executable, "-c", "import time; time.sleep(5)"], self.root, 0.03)
        self.assertEqual(result["exit_code"], 124)
        self.assertTrue(result["timed_out"])

    def test_source_change_invalidates(self):
        (self.root / "source.py").write_text("a=1\n")
        old = gate.source_fingerprint(self.root)
        (self.root / "source.py").write_text("a=2\n")
        self.assertNotEqual(old, gate.source_fingerprint(self.root))

    def test_evidence_excluded_from_source(self):
        old = gate.source_fingerprint(self.root)
        (self.root / "reports").mkdir()
        (self.root / "reports/run.json").write_text("{}")
        self.assertEqual(old, gate.source_fingerprint(self.root))

    def test_unknown_module_rejected(self):
        with self.assertRaises(gate.GateError):
            gate.precheck("M99", {"modules": [{"id": "M00"}]}, {})

    def test_single_writer(self):
        with gate.writer_lock(self.root):
            with self.assertRaises(gate.GateError):
                with gate.writer_lock(self.root):
                    self.fail("second writer entered")

    def test_atomic_index(self):
        gate.atomic_json(self.root / "index.json", {"one": 1})
        gate.atomic_json(self.root / "index.json", {"two": 2})
        self.assertEqual(json.loads((self.root / "index.json").read_text()), {"two": 2})

    def test_merge_requires_ci(self):
        with self.assertRaises(gate.GateError):
            gate.validate_merge_receipt({"state": "MERGED_VERIFIED", "ci_conclusion": "failure"}, "a")

    def test_merge_requires_matching_source(self):
        receipt = {"state": "MERGED_VERIFIED", "ci_conclusion": "success", "source_digest": "wrong"}
        with self.assertRaises(gate.GateError):
            gate.validate_merge_receipt(receipt, "actual")

    def test_missing_chain_rejected(self):
        with self.assertRaises(gate.GateError):
            gate.audit_chain(self.root, {"M00": {"run": "M00/absent", "digest": "a"}}, "source")

    def test_no_self_hash(self):
        self.result["artifacts"] = {"gate.json": "a" * 64}
        with self.assertRaises(gate.GateError):
            self.check()

    def test_interrupted_attempt_nonpassing(self):
        attempt = copy.deepcopy(self.result)
        attempt["status"] = "ACTIVE"
        with self.assertRaises(gate.GateError):
            gate.require_pass(attempt)

    def remote_fixture(self):
        pr = {"merged": True, "merge_commit_sha": "merged", "head": {"sha": "head", "repo": {"full_name": REPOSITORY}},
              "base": {"ref": "main", "repo": {"full_name": REPOSITORY}}}
        branch = {"protected": True, "commit": {"sha": "merged"}}
        checks = {"total_count": 1, "check_runs": [{"name": "M00 cumulative gate", "status": "completed",
                                                   "conclusion": "success", "app": {"slug": "github-actions"}}]}
        workflows = {"workflow_runs": [{"id": 1, "head_sha": "head", "path": ".github/workflows/gates.yml",
                                         "status": "completed", "conclusion": "success", "event": "pull_request"}]}
        artifacts = {"artifacts": [{"name": "M00-evidence-1-1", "expired": False, "digest": "sha256:fixture", "size_in_bytes": 100}]}
        return [pr, branch, checks, workflows, artifacts, "head", "merged"]

    def test_ci_merge_workflow_positive_fixture(self):
        run, artifacts = validate_remote(*self.remote_fixture())
        self.assertEqual(run["id"], 1)
        self.assertEqual(len(artifacts), 1)

    def test_ci_skipped_gate_blocks_merge(self):
        fixture = self.remote_fixture()
        fixture[2]["check_runs"][0]["conclusion"] = "skipped"
        with self.assertRaises(gate.GateError):
            validate_remote(*fixture)

    def test_ci_failed_gate_blocks_merge(self):
        fixture = self.remote_fixture()
        fixture[2]["check_runs"][0]["conclusion"] = "failure"
        with self.assertRaises(gate.GateError):
            validate_remote(*fixture)

    def test_expired_ci_evidence_blocks_merge(self):
        fixture = self.remote_fixture()
        fixture[4]["artifacts"][0]["expired"] = True
        with self.assertRaises(gate.GateError):
            validate_remote(*fixture)

    def test_unprotected_branch_blocks_merge(self):
        fixture = self.remote_fixture()
        fixture[1]["protected"] = False
        with self.assertRaises(gate.GateError):
            validate_remote(*fixture)

    def test_moved_default_branch_blocks_merge(self):
        fixture = self.remote_fixture()
        fixture[1]["commit"]["sha"] = "newer"
        with self.assertRaises(gate.GateError):
            validate_remote(*fixture)

    def test_wrong_workflow_source_blocks_merge(self):
        fixture = self.remote_fixture()
        fixture[3]["workflow_runs"][0]["head_sha"] = "other"
        with self.assertRaises(gate.GateError):
            validate_remote(*fixture)

    def test_paginated_checks_block_merge(self):
        fixture = self.remote_fixture()
        fixture[2]["total_count"] = 101
        with self.assertRaises(gate.GateError):
            validate_remote(*fixture)

    def test_real_gate_failure_preserves_attempt(self):
        # Run the actual CLI with a deliberately invalid smoke fixture, not a mock PASS/FAIL.
        sandbox = self.root / "checkout"
        sandbox.mkdir()
        for path in gate.source_files(gate.ROOT):
            destination = sandbox / path.relative_to(gate.ROOT)
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, destination)
        env = os.environ.copy()
        env.pop("GIT_DIR", None)
        env.pop("GIT_WORK_TREE", None)
        for args in (["init", "-q"], ["add", "."], ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                                                        "commit", "-qm", "isolated negative fixture"]):
            subprocess.run(["git", *args], cwd=sandbox, env=env, check=True, capture_output=True)
        (sandbox / "fixtures/positive.json").write_text('{"case":"deliberately-invalid"}\n')
        result = subprocess.run([gate.sys.executable, "-m", "tools.gate", "gate", "--module", "M00"],
                                cwd=sandbox, env=env, capture_output=True, text=True, timeout=30)
        self.assertNotEqual(result.returncode, 0)
        attempts = list((sandbox / "reports/M00").glob("*/gate.json"))
        self.assertEqual(len(attempts), 1)
        attempt = json.loads(attempts[0].read_text())
        self.assertEqual(attempt["status"], "FAIL")
        self.assertIn("Positive fixture missing", attempt["error"])
        self.assertEqual(json.loads((sandbox / "reports/index.json").read_text()), {})

    def test_real_m02_rejection_has_no_attempt(self):
        sandbox = self.root / "early-checkout"
        sandbox.mkdir()
        for path in gate.source_files(gate.ROOT):
            destination = sandbox / path.relative_to(gate.ROOT)
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, destination)
        result = gate.run_command([gate.sys.executable, "-m", "tools.gate", "gate", "--module", "M02"], sandbox)
        self.assertNotEqual(result["exit_code"], 0)
        self.assertIn("not MERGED_VERIFIED", result["stderr"])
        self.assertFalse((sandbox / "reports/M02").exists())
