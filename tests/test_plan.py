"""PLAN acceptance: schedule, coverage, freshness and truthful progress."""
import copy
import json
from pathlib import Path
import tempfile
import unittest

from tools import gate, plan


class PlanTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.execution = plan.load_plan(gate.ROOT)
        self.manifest = gate.read_json(gate.ROOT / "gates/manifest.json")
        self.coverage = gate.read_json(gate.ROOT / "gates/coverage.json")

    def test_exact_phased_order(self):
        self.assertEqual(plan.ORDER, [s["id"] for s in self.execution["checkpoints"]])

    def test_all_28_requirements_preserved(self):
        plan.validate(self.execution, self.manifest, self.coverage, gate.ROOT)
        self.assertEqual(len(self.manifest["modules"]), 28)

    def test_missing_coverage_blocks(self):
        self.coverage["requirements"].pop()
        with self.assertRaises(gate.GateError):
            plan.validate(self.execution, self.manifest, self.coverage, gate.ROOT)

    def test_modified_original_requirement_blocks(self):
        self.manifest["modules"][1]["requirements"] += " altered"
        with self.assertRaises(gate.GateError):
            plan.validate(self.execution, self.manifest, self.coverage, gate.ROOT)

    def test_unnamed_future_test_blocks(self):
        self.coverage["requirements"][-1]["assignments"][0]["test_id"] = ""
        with self.assertRaises(gate.GateError):
            plan.validate(self.execution, self.manifest, self.coverage, gate.ROOT)

    def test_future_pass_is_not_scheduled(self):
        self.coverage["requirements"][-1]["assignments"][0]["state"] = "PASS"
        with self.assertRaises(gate.GateError):
            plan.validate(self.execution, self.manifest, self.coverage, gate.ROOT)

    def test_cyclic_dependency_blocks(self):
        self.execution["checkpoints"][1]["predecessors"] = ["M01"]
        with self.assertRaises(gate.GateError):
            plan.validate(self.execution, self.manifest, self.coverage, gate.ROOT)

    def test_jump_rejected_before_execution(self):
        with self.assertRaises(gate.GateError):
            plan.precheck("M14", self.execution, {})

    def test_unknown_checkpoint_rejected(self):
        with self.assertRaises(gate.GateError):
            plan.precheck("M99", self.execution, {})

    def test_split_a_does_not_close_module(self):
        states = {s["id"]: {"state": "MERGED_VERIFIED"} for s in self.execution["checkpoints"]}
        for original in ("M05", "M12", "M13", "M21"):
            states[original + "B"]["state"] = "NOT_RUN"
            self.assertNotIn(original, plan.completed_modules(self.execution, states))

    def test_all_parts_close_module_once(self):
        states = {s["id"]: {"state": "MERGED_VERIFIED"} for s in self.execution["checkpoints"]}
        completed = plan.completed_modules(self.execution, states)
        self.assertEqual(len(completed), 28)
        self.assertNotIn("PLAN", completed)

    def test_final_verification_rejects_missing_part(self):
        states = {s["id"]: {"state": "MERGED_VERIFIED"} for s in self.execution["checkpoints"]}
        states.pop("M21B")
        with self.assertRaises(gate.GateError):
            plan.require_complete(self.execution, states)

    def test_per_module_fingerprint_ignores_unrelated_work(self):
        (self.root / "domain").mkdir()
        (self.root / "domain/a.rs").write_text("first")
        step = {"input_paths": ["domain/**"]}
        before = plan.input_fingerprint(self.root, step)
        (self.root / "unrelated.txt").write_text("other")
        self.assertEqual(before, plan.input_fingerprint(self.root, step))

    def test_relevant_change_invalidates_input(self):
        (self.root / "domain").mkdir()
        p = self.root / "domain/a.rs"
        p.write_text("first")
        step = {"input_paths": ["domain/**"]}
        before = plan.input_fingerprint(self.root, step)
        p.write_text("changed")
        self.assertNotEqual(before, plan.input_fingerprint(self.root, step))

    def test_generated_progress_excluded(self):
        before = gate.source_fingerprint(self.root)
        (self.root / "PROJECT_TRACKER.md").write_text("generated progress")
        self.assertEqual(before, gate.source_fingerprint(self.root))

    def test_missing_declared_path_is_in_fingerprint(self):
        step = {"input_paths": ["domain/**"]}
        before = plan.input_fingerprint(self.root, step)
        (self.root / "domain").mkdir()
        (self.root / "domain/a.rs").write_text("new")
        self.assertNotEqual(before, plan.input_fingerprint(self.root, step))

    def test_stale_validation_blocks(self):
        with self.assertRaises(gate.GateError):
            plan.validate_current_inputs({"input_digests": {"M00": "old"}}, {"M00": "new"})

    def test_future_suite_not_counted_as_executed(self):
        ids = plan.expected_tests(self.execution, "PLAN")
        self.assertTrue(all(t.startswith(("tests.test_gate.", "tests.test_plan.")) for t in ids))
        self.assertFalse(any(t.startswith("acceptance.") for t in ids))

    def test_tracker_is_not_authority(self):
        (self.root / "PROJECT_TRACKER.md").write_text("ALL PASS")
        with self.assertRaises(gate.GateError):
            plan.precheck("M01", self.execution, {})

    def test_snapshot_does_not_mutate_receipt(self):
        receipt = {"state": "MERGED_VERIFIED", "source_digest": "historic"}
        prior = copy.deepcopy(receipt)
        plan.render_tracker(self.execution, {"M00": receipt}, "branch", "next")
        self.assertEqual(receipt, prior)

    def test_full_budget_inventory_preserved(self):
        targets = self.coverage["budgets"]
        self.assertEqual(targets["edit_to_frame_p95_ms"], 200)
        self.assertEqual(targets["simple_geometry_ms"], 100)
        self.assertEqual(targets["voice_preview_ms"], 1000)
        self.assertEqual(targets["voice_geometry_ms"], 2000)
        self.assertEqual(targets["model_dimension_error_mm"], 1)

    def test_plan_is_maintenance_not_original_module(self):
        step = next(s for s in self.execution["checkpoints"] if s["id"] == "PLAN")
        self.assertIsNone(step["module"])
        self.assertEqual(plan.completed_modules(self.execution, {"PLAN": {"state": "MERGED_VERIFIED"}}), [])

    def test_missing_split_owner_blocks(self):
        row = next(r for r in self.coverage["requirements"] if r["id"] == "M05.acceptance")
        row["assignments"] = row["assignments"][:1]
        with self.assertRaises(gate.GateError):
            plan.validate(self.execution, self.manifest, self.coverage, gate.ROOT)

    def test_private_source_documents_excluded(self):
        (self.root / "docs").mkdir()
        (self.root / "gates").mkdir()
        (self.root / "docs/execution-strategy.md").write_text("private prompt")
        (self.root / "gates/manual-pages.json").write_text("private manual")
        self.assertEqual(list(gate.source_files(self.root)), [])

    def test_public_inventory_does_not_embed_source_pages(self):
        inventory = gate.read_json(gate.ROOT / "gates/cross-cutting.json")
        for page in inventory["pages"].values():
            self.assertEqual(set(page), {"source_text_sha256", "criteria"})
            self.assertEqual(len(page["source_text_sha256"]), 64)
            self.assertTrue(page["criteria"])
        for row in self.coverage["requirements"]:
            self.assertNotIn("text", row)
            self.assertEqual(len(row["source_text_sha256"]), 64)

    def test_development_allows_local_phase1_prefix(self):
        index = {'M00': {'state': 'MERGED_VERIFIED'}, 'PLAN': {'state': 'LOCAL_PASS'}}
        plan.precheck('M01', self.execution, index, development=True)
        with self.assertRaises(gate.GateError):
            plan.precheck('M01', self.execution, index)

    def test_development_rejects_failed_missing_and_phase2(self):
        for state in ('FAIL', 'ACTIVE', 'QUEUED'):
            with self.assertRaises(gate.GateError):
                plan.precheck('M01', self.execution, {'M00': {'state': 'MERGED_VERIFIED'}, 'PLAN': {'state': state}}, development=True)
        with self.assertRaises(gate.GateError):
            plan.precheck('M04', self.execution, {}, development=True)

    def test_development_never_closes_release(self):
        index = {s['id']: {'state': 'LOCAL_PASS'} for s in self.execution['checkpoints']}
        self.assertEqual(plan.completed_modules(self.execution, index), [])
        with self.assertRaises(gate.GateError):
            plan.require_complete(self.execution, index)

    def test_development_rejects_changed_predecessor_evidence(self):
        directory = self.root / 'reports/PLAN/example'
        directory.mkdir(parents=True)
        (directory / 'gate.json').write_text('changed')
        attempt = {'previous_local_evidence': {'PLAN/example': 'original'}}
        with self.assertRaises(gate.GateError):
            plan.audit_local_links(self.root, attempt)
