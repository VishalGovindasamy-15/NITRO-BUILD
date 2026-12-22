"""Versioned execution schedule; generated progress is never an authority."""
import fnmatch
from pathlib import Path
import sys
import datetime
import uuid

from tools import gate

ORDER = "M00 PLAN M01 M02 M03 M05A M13A M14 M15 M04 M05B M16 M17 M18 M19 M06 M07 M08 M22 M20 M21A M09 M10 M12A M13B M21B M11 M12B M23 M24 M25 M26 M27".split()
CROSS_PAGES = list(range(1, 21)) + list(range(35, 40))
ORIGINAL_MANIFEST_SHA256 = '838d6e22023edc5a09fe4ab3c97afbe2ab856931ee10816f05b3ebb1c3259381'
CROSS_INVENTORY_SHA256 = 'bd4e465428fcf7b4148920a18e098c5f9970a408204787db114de990015fb746'
BUDGETS_DIGEST = '438fad0242aec192c7d46d4f769422f3df6e4a601597fae0c816471f50eea9ef'


def load_plan(root):
    return gate.read_json(root / "gates/execution-plan.json")


def prefix(execution, checkpoint):
    steps = execution["checkpoints"]
    ids = [s["id"] for s in steps]
    if checkpoint not in ids:
        raise gate.GateError(f"Unknown checkpoint {checkpoint}")
    return steps[:ids.index(checkpoint) + 1]


def expected_tests(execution, checkpoint):
    return [test for step in prefix(execution, checkpoint) for test in step["expected_tests"]]


def requirement_inventory(original, pages):
    import re
    inventory = {}
    for module in original["modules"]:
        text = module["requirements"]
        matches = list(re.finditer(r"^ (Build|Test to pass|Measure|Evidence)\s+", text, re.M))
        categories = {"Build": "build", "Test to pass": "acceptance", "Measure": "measure", "Evidence": "evidence"}
        for n, match in enumerate(matches):
            end = matches[n + 1].start() if n + 1 < len(matches) else len(text)
            inventory[module["id"] + "." + categories[match.group(1)]] = gate.hashlib.sha256(text[match.end():end].strip().encode()).hexdigest()
    inventory.update({f"PAGE-{p:02}": pages["pages"][str(p)]["source_text_sha256"] for p in CROSS_PAGES})
    return inventory


def validate(execution, manifest, coverage, root):
    if gate.file_hash(root / "gates/manifest.json") != ORIGINAL_MANIFEST_SHA256 or gate.file_hash(root / "gates/cross-cutting.json") != CROSS_INVENTORY_SHA256:
        raise gate.GateError("Frozen original acceptance inventory changed")
    if gate.digest(coverage["budgets"]) != BUDGETS_DIGEST:
        raise gate.GateError("Original budget inventory changed")
    original = gate.read_json(root / "gates/manifest.json")
    pages = gate.read_json(root / "gates/cross-cutting.json")
    if execution.get("schema_version") != 1 or execution.get("id") != "P1":
        raise gate.GateError("Unsupported execution plan")
    if [s["id"] for s in execution["checkpoints"]] != ORDER:
        raise gate.GateError("Execution sequence differs from approved P1")
    for data in (manifest, execution, coverage, pages):
        if data.get("manual_sha256") != original["manual_sha256"]:
            raise gate.GateError("Original manual digest changed")
    if len(manifest["modules"]) != 28:
        raise gate.GateError("All 28 original modules are mandatory")
    for current, frozen in zip(manifest["modules"], original["modules"], strict=True):
        for key in ("id", "title", "requirements", "specification_page"):
            if current[key] != frozen[key]:
                raise gate.GateError("Original requirement modified: " + frozen["id"])
    parts = execution["original_module_parts"]
    if set(parts) != {f"M{i:02}" for i in range(28)}:
        raise gate.GateError("Original module closure map incomplete")
    steps = {s["id"]: s for s in execution["checkpoints"]}
    if steps["M00"]["expected_tests"] != original["modules"][0]["expected_tests"]:
        raise gate.GateError("Original M00 regression registry changed")
    for n, checkpoint in enumerate(ORDER):
        step = steps[checkpoint]
        if step["predecessors"] != ([] if n == 0 else [ORDER[n - 1]]):
            raise gate.GateError("Invalid predecessor edge: " + checkpoint)
        if not step["input_paths"] or any(p == "**" or ".." in Path(p).parts or Path(p).is_absolute() for p in step["input_paths"]):
            raise gate.GateError("Explicit safe input paths required")
        if not step["expected_tests"] or len(step["expected_tests"]) != len(set(step["expected_tests"])):
            raise gate.GateError("Nonempty unique test registry required")
        if checkpoint == "PLAN":
            if step["module"] is not None:
                raise gate.GateError("PLAN is not an original module")
        elif checkpoint not in parts.get(step["module"], []):
            raise gate.GateError("Checkpoint has no original-module owner")
    for module, checkpoints in parts.items():
        wanted = [module + "A", module + "B"] if module in {"M05", "M12", "M13", "M21"} else [module]
        if checkpoints != wanted:
            raise gate.GateError("Incomplete split closure: " + module)
    inventory = requirement_inventory(original, pages)
    rows = coverage["requirements"]
    if len(rows) != len(inventory) or {r["id"] for r in rows} != set(inventory):
        raise gate.GateError("Missing or duplicate requirement coverage")
    for row in rows:
        if row["source_text_sha256"] != inventory[row["id"]] or not row["assignments"]:
            raise gate.GateError("Missing or altered requirement text")
        if row["id"].startswith("PAGE-"):
            page = str(int(row["id"][5:]))
            if row.get("criterion_ids") != pages["pages"][page]["criteria"]:
                raise gate.GateError("Cross-cutting criterion coverage changed")
        for assigned in row["assignments"]:
            checkpoint = assigned["checkpoint"]
            step = steps.get(checkpoint)
            test = assigned["test_id"]
            if not step or not test:
                raise gate.GateError("Named test and owning checkpoint required")
            if step["implemented"]:
                allowed = step["expected_tests"] + [f"checks.{checkpoint}.{name}" for name in step["required_checks"] + ["evidence"]]
                if assigned["state"] != "REGISTERED" or test not in allowed:
                    raise gate.GateError("Active coverage does not map to a registered check")
            elif assigned["state"] != "SCHEDULED" or test not in step["expected_tests"]:
                raise gate.GateError("Future acceptance must be explicitly scheduled, never passed or skipped")
        if row["module"]:
            owners = {a["checkpoint"] for a in row["assignments"]}
            if not set(parts[row["module"]]).issubset(owners):
                raise gate.GateError("A split requirement has lost checkpoint ownership")
    # Targets are immutable engineering inputs, not tunable pass flags.
    required = {"edit_to_frame_p95_ms": 200, "simple_geometry_ms": 100, "voice_preview_ms": 1000,
                "voice_geometry_ms": 2000, "model_dimension_error_mm": 1, "desktop_frame_p95_ms": 16.7,
                "phone_frame_p95_ms": 33.4, "speech_cases_min": 27, "speech_cases_total": 30,
                "trials_per_case": 10, "trials_passing_min": 9, "stale_commits_max": 0}
    if any(coverage["budgets"].get(k) != v for k, v in required.items()):
        raise gate.GateError("Manual performance/accuracy target changed")


def precheck(checkpoint, execution, index, development=False):
    if development and checkpoint not in ORDER[:ORDER.index("M15") + 1]:
        raise gate.GateError("Deferred merging is authorized only through Phase 1 / M15")
    allowed = {"MERGED_VERIFIED", "LOCAL_PASS", "CI_PASS"} if development else {"MERGED_VERIFIED"}
    for step in prefix(execution, checkpoint)[:-1]:
        if index.get(step["id"], {}).get("state") not in allowed:
            raise gate.GateError(f"Cannot run {checkpoint}: {step['id']} is not MERGED_VERIFIED")


def input_fingerprint(root, step):
    files = list(gate.source_files(root))
    selected = {}
    for pattern in step["input_paths"]:
        names = {p.relative_to(root).as_posix(): gate.file_hash(p) for p in files
                 if fnmatch.fnmatchcase(p.relative_to(root).as_posix(), pattern)}
        selected[pattern] = names or {"absent": True}
    return gate.digest({"files": selected, "environment": gate.environment_identity()})


def current_inputs(root, execution, checkpoint):
    return {s["id"]: input_fingerprint(root, s) for s in prefix(execution, checkpoint)}


def validate_current_inputs(attempt, current):
    if any(attempt.get("input_digests", {}).get(cp) != value for cp, value in current.items()):
        raise gate.GateError("Stale checkpoint inputs; rerun cumulative gate")


def completed_modules(execution, index):
    return [module for module, checkpoints in execution["original_module_parts"].items()
            if all(index.get(cp, {}).get("state") == "MERGED_VERIFIED" for cp in checkpoints)]


def require_complete(execution, index):
    if len(completed_modules(execution, index)) != 28 or index.get("PLAN", {}).get("state") != "MERGED_VERIFIED":
        raise gate.GateError("All original modules, split checkpoints and PLAN must be MERGED_VERIFIED")


def safe_report(root, relative):
    path = Path(relative)
    if path.is_absolute() or ".." in path.parts:
        raise gate.GateError("Unsafe evidence path")
    return root / "reports" / path


def audit_history(root, index):
    for checkpoint, entry in index.items():
        directory = safe_report(root, entry["run"])
        path = directory / "gate.json"
        if not path.is_file() or gate.file_hash(path) != entry["digest"]:
            raise gate.GateError("Missing or altered evidence: " + checkpoint)
        attempt = gate.read_json(path)
        gate.require_pass(attempt)
        audit_local_links(root, attempt)
        gate.validate_result(attempt, attempt["expected"], directory)
        if entry.get("state") == "MERGED_VERIFIED":
            receipt_path = root / "reports/merges" / (checkpoint + ".json")
            receipt = gate.read_json(receipt_path)
            gate.validate_merge_receipt(receipt, attempt["source_digest"])
            if checkpoint == "M00":
                frozen = gate.read_json(root / "gates/history/M00-receipt.json")
                if receipt != frozen:
                    raise gate.GateError("Historical M00 receipt changed")
                if not entry.get("historical_recovery") and receipt["integrated_run_digest"] != entry["digest"]:
                    raise gate.GateError("Original M00 integrated evidence does not match its receipt")
            elif receipt["integrated_run_digest"] != entry["digest"]:
                raise gate.GateError("Integrated receipt does not match evidence")
            if entry.get("receipt_digest") and gate.file_hash(receipt_path) != entry["receipt_digest"]:
                raise gate.GateError("Receipt hash changed")


def audit_local_links(root, attempt):
    for relative, expected in attempt.get("previous_local_evidence", {}).items():
        if gate.file_hash(safe_report(root, relative) / "gate.json") != expected:
            raise gate.GateError("Predecessor local evidence changed")


def audit_current(root, index, execution):
    audit_history(root, index)
    for checkpoint, entry in index.items():
        validation = entry.get("current_validation")
        if not validation:
            if checkpoint == "M00":
                raise gate.GateError("M00 history retained; current baseline requires PLAN cumulative revalidation")
            validation = entry
        directory = safe_report(root, validation["run"])
        path = directory / "gate.json"
        if gate.file_hash(path) != validation["digest"]:
            raise gate.GateError("Current validation digest changed")
        attempt = gate.read_json(path)
        gate.require_pass(attempt)
        audit_local_links(root, attempt)
        validate_current_inputs(attempt, current_inputs(root, execution, checkpoint))
        target = attempt["module"]
        gate.validate_result(attempt, expected_tests(execution, target), directory)
        for previous, expected_receipt in attempt.get("previous_receipts", {}).items():
            if gate.file_hash(root / "reports/merges" / (previous + ".json")) != expected_receipt:
                raise gate.GateError("Predecessor receipt changed; invalidate successor validation")


def coverage_check():
    root = gate.ROOT
    execution = load_plan(root)
    data = gate.read_json(root / "gates/coverage.json")
    validate(execution, gate.read_json(root / "gates/manifest.json"), data, root)
    return {"requirements": len(data["requirements"]), "checkpoints": len(execution["checkpoints"]),
            "original_modules": 28, "future_tests": "SCHEDULED; not executed or certified"}


def render_tracker(execution, index, branch, next_command, error=None, attempt=None):
    completed = completed_modules(execution, index)
    active = next((s["id"] for s in execution["checkpoints"] if index.get(s["id"], {}).get("state") != "MERGED_VERIFIED"), "complete")
    lines = ["# NITRO BUILD | Project tracker", "", f"Generated UTC: {gate.utc()} · Plan {execution['id']}", "",
             f"Verified original modules: **{len(completed)}/28**. Integrated verification pending: **{active}**.",
             f"Branch: `{branch}`. This generated view never authorizes progression.", "",
             f"Blocker: {error or 'none recorded'}", "", "| Phase | Checkpoint | Original module | State | Evidence / PR / CI |",
             "| --- | --- | --- | --- | --- |"]
    for step in execution["checkpoints"]:
        entry = index.get(step["id"], {})
        state = entry.get("state", "QUEUED")
        if attempt and attempt["module"] == step["id"] and attempt["status"] != "PASS":
            state = attempt["status"]
        evidence = " · ".join(str(entry[k]) for k in ("run", "pr_url", "ci_url") if entry.get(k)) or "—"
        lines.append(f"| {step['phase']} | {step['id']} | {step['module'] or 'maintenance'} | {state} | {evidence} |")
    lines += ["", "A checkpoints alone never close an original module. Future acceptance is scheduled, not skipped or passed.", "",
              "## Latest measurements", ""]
    if attempt:
        lines += [f"{attempt['module']}: {len(attempt['executed'])}/{len(attempt['expected'])} executed; "
                  f"{len(attempt['failed'])} failed; {len(attempt['skipped'])} skipped.", ""]
        for metric in attempt.get("metrics", []):
            lines.append(f"- {metric['name']}: {metric['value']:.3f} {metric['unit']}")
    else:
        lines += ["No current attempt selected. Product latency, frames, RAM/VRAM and model measurements are not yet claimed."]
    lines += ["", "## Next command", "", "```sh", next_command, "```", ""]
    return "\n".join(lines)


def tracker(root, error=None, attempt=None):
    execution = load_plan(root)
    index_path = root / "reports/index.json"
    index = gate.read_json(index_path) if index_path.exists() else {}
    branch_result = gate.run_command(["git", "branch", "--show-current"], root)
    branch = branch_result["stdout"].strip() or "detached"
    active = next((s["id"] for s in execution["checkpoints"] if index.get(s["id"], {}).get("state") != "MERGED_VERIFIED"), "M27")
    blockers_path = root / "reports/blockers.json"
    blockers = gate.read_json(blockers_path) if blockers_path.exists() else {}
    error = error or blockers.get(active, {}).get("reason")
    if not attempt and index:
        latest = next((index[s["id"]] for s in reversed(execution["checkpoints"]) if s["id"] in index), None)
        if latest:
            try:
                attempt = gate.read_json(safe_report(root, latest["run"]) / "gate.json")
            except (OSError, ValueError):
                pass
    from tools.develop import next_checkpoint
    development_next = next_checkpoint(execution, index)
    display = dict(index)
    if development_next in blockers and development_next not in index:
        display[development_next] = {"state": "BLOCKED", "run": blockers[development_next].get("evidence", "—")}
        error = error or blockers[development_next]["reason"]
    text = render_tracker(execution, display, branch, f"make gate MODULE={active}", error, attempt)
    text += ("\n## Phase 1 development (merges deferred by user)\n\n"
             + (f"Next local checkpoint: **{development_next}**. Run `make develop MODULE={development_next}`.\n"
                if development_next else "Local Phase 1 sequence passed; merge reconciliation remains mandatory.\n")
             + "Local/CI PASS is not MERGED_VERIFIED. Every run rechecks cumulative acceptance.\n")
    if development_next and development_next in blockers:
        text += "\nCurrent local blocker for " + development_next + " — " + blockers[development_next]["reason"] + "\n"
    (root / "PROJECT_TRACKER.md").write_text(text)
    (root / "reports").mkdir(exist_ok=True)
    (root / "reports/PROJECT_TRACKER.md").write_text(text)
    return text


def status(root, complete=False):
    execution = load_plan(root)
    index_path = root / "reports/index.json"
    index = gate.read_json(index_path) if index_path.exists() else {}
    try:
        coverage_check()
        audit_current(root, index, execution)
        if complete:
            require_complete(execution, index)
        active = next((s["id"] for s in execution["checkpoints"] if index.get(s["id"], {}).get("state") != "MERGED_VERIFIED"), None)
        tracker(root)
        return (f"{active}: {index.get(active, {}).get('state', 'QUEUED')}; earliest incomplete checkpoint; "
                f"{len(completed_modules(execution, index))}/28 original modules verified") if active else "All 28 original modules and PLAN MERGED_VERIFIED"
    except (gate.GateError, OSError, ValueError, KeyError) as exc:
        tracker(root, str(exc))
        raise gate.GateError(str(exc)) from exc


def run(checkpoint, development=False):
    root = gate.ROOT
    execution = load_plan(root)
    coverage_check()
    index_path = root / "reports/index.json"
    index = gate.read_json(index_path) if index_path.exists() else {}
    precheck(checkpoint, execution, index, development=development)
    steps = prefix(execution, checkpoint)
    if any(not step["implemented"] for step in steps):
        raise gate.GateError(f"{checkpoint}: scheduled acceptance is not implemented; no fixture substitution")
    if any(step.get("executor") not in {"engineering", "geometry", "domain", "protocol", "editor", "model"} for step in steps):
        raise gate.GateError("Product checkpoint requires its registered build/lint/smoke/benchmark executor; engineering checks cannot substitute")
    with gate.writer_lock(root / "reports"):
        index = gate.read_json(index_path) if index_path.exists() else {}
        precheck(checkpoint, execution, index, development=development)
        audit_history(root, index)
        inputs = current_inputs(root, execution, checkpoint)
        source = gate.source_fingerprint(root)
        run_id = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%S") + "-" + uuid.uuid4().hex[:10]
        directory = root / "reports" / checkpoint / run_id
        raw = directory / "raw"
        raw.mkdir(parents=True)
        prior_receipts = {s["id"]: gate.file_hash(root / "reports/merges" / (s["id"] + ".json"))
                          for s in steps[:-1] if index[s["id"]]["state"] == "MERGED_VERIFIED"}
        attempt = {"schema_version": 2, "plan": execution["id"], "module": checkpoint, "run_id": run_id,
                   "started_utc": gate.utc(), "status": "ACTIVE", "source_digest": source,
                   "environment_id": gate.digest(gate.environment_identity()), "input_digests": inputs,
                   "previous_evidence_digest": gate.digest(prior_receipts), "previous_receipts": prior_receipts,
                   "development_only": development,
                   "previous_local_evidence": {index[s["id"]]["run"]: index[s["id"]]["digest"]
                                               for s in steps[:-1] if index[s["id"]]["state"] != "MERGED_VERIFIED"},
                   "command": ["make", "gate", "MODULE=" + checkpoint], "expected": expected_tests(execution, checkpoint),
                   "executed": [], "failed": [], "skipped": [], "xfail": [], "exit_code": 1, "artifacts": {}, "metrics": []}
        gate.atomic_json(directory / "gate.json", attempt)
        tracker(root, attempt=attempt)
        try:
            attempt.update(gate.git_info())
            gate.atomic_json(raw / "environment.json", gate.doctor())
            for name, function in [("build", gate.build), ("lint", gate.lint), ("smoke", gate.smoke),
                                   ("provenance", gate.provenance), ("coverage", coverage_check)]:
                gate.atomic_json(raw / (name + ".json"), {"command": f"{function.__module__}.{function.__name__}()",
                                                         "exit_code": 0, "result": function()})
            if any(step.get("executor") == "geometry" for step in steps):
                from tools import m01
                for name in ("build", "lint", "provenance", "smoke"):
                    gate.atomic_json(raw / ("geometry-" + name + ".json"), getattr(m01, name)())
            if any(step.get("executor") == "domain" for step in steps):
                from tools import m02
                for name in ("build", "lint", "smoke"):
                    gate.atomic_json(raw / ("domain-" + name + ".json"), getattr(m02, name)())
            if any(step.get("executor") == "protocol" for step in steps):
                from tools import m03
                for name in ("build", "lint", "smoke"):
                    gate.atomic_json(raw / ("protocol-" + name + ".json"), getattr(m03, name)())
            if any(step.get("executor") == "editor" for step in steps):
                from tools import m05a
                for name in ("build", "lint", "smoke"):
                    gate.atomic_json(raw / ("editor-" + name + ".json"), getattr(m05a, name)())
            if any(step.get("executor") == "model" for step in steps):
                from tools import m13a
                for name in ("build", "smoke"):
                    gate.atomic_json(raw / ("model-" + name + ".json"), getattr(m13a, name)())
            result = gate.run_command([sys.executable, "-m", "tools.test_runner", "--through", checkpoint,
                                       "--output", str(raw / "tests.json"), "--artifacts", str(raw / "acceptance")], root, timeout=1200)
            gate.atomic_json(raw / "test-command.json", result)
            (raw / "tests.log").write_text(result["stdout"] + result["stderr"])
            tests = gate.read_json(raw / "tests.json")
            for name in ("executed", "failed", "skipped", "xfail"):
                attempt[name] = tests[name]
            attempt["exit_code"] = result["exit_code"]
            measured = gate.benchmark()
            gate.atomic_json(raw / "benchmark.json", measured)
            attempt["metrics"] = measured["metrics"]
            if any(step.get("executor") == "geometry" for step in steps):
                geometry_metrics = m01.benchmark()
                gate.atomic_json(raw / "geometry-benchmark.json", geometry_metrics)
                attempt["metrics"] += geometry_metrics["metrics"]
            if any(step.get("executor") == "domain" for step in steps):
                domain_metrics = m02.benchmark()
                gate.atomic_json(raw / "domain-benchmark.json", domain_metrics)
                attempt["metrics"] += domain_metrics["metrics"]
            if any(step.get("executor") == "protocol" for step in steps):
                protocol_metrics = m03.benchmark()
                gate.atomic_json(raw / "protocol-benchmark.json", protocol_metrics)
                attempt["metrics"] += protocol_metrics["metrics"]
            if any(step.get("executor") == "editor" for step in steps):
                editor_metrics = m05a.benchmark(raw / "acceptance")
                gate.atomic_json(raw / "editor-benchmark.json", editor_metrics)
                attempt["metrics"] += editor_metrics["metrics"]
            if any(step.get("executor") == "model" for step in steps):
                model_metrics = m13a.benchmark(raw / "acceptance" / "model")
                gate.atomic_json(raw / "model-benchmark.json", model_metrics)
                attempt["metrics"] += model_metrics["metrics"]
            validate_current_inputs(attempt, current_inputs(root, execution, checkpoint))
            if source != gate.source_fingerprint(root):
                raise gate.GateError("Source changed during acceptance")
            attempt["artifacts"] = {p.relative_to(directory).as_posix(): gate.file_hash(p) for p in raw.rglob("*") if p.is_file()}
            gate.validate_result(attempt, expected_tests(execution, checkpoint), directory)
            attempt["status"] = "PASS"
        except (gate.GateError, OSError, ValueError, KeyError) as exc:
            attempt.update(status="FAIL", exit_code=1, error=str(exc))
        attempt["ended_utc"] = gate.utc()
        (directory / "report.md").write_text(f"# {checkpoint} {attempt['status']}\n\n"
            f"{len(attempt['executed'])}/{len(attempt['expected'])} registered cumulative tests; "
            f"{len(attempt['failed'])} failures; {len(attempt['skipped'])} skips.\n\n"
            f"{attempt.get('error', 'Local PASS only; required CI and integrated merge verification remain mandatory.')}\n\n"
            "Historical receipts are immutable. Current input fingerprints and cumulative revalidation are sealed here. "
            "Raw bootstrap/resource samples, stage results and complete logs are under raw/. "
            "No product voice, geometry or device certification is claimed by PLAN.\n")
        attempt["artifacts"] = {p.relative_to(directory).as_posix(): gate.file_hash(p) for p in directory.rglob("*")
                                if p.is_file() and p.name != "gate.json"}
        gate.atomic_json(directory / "gate.json", attempt)
        validation = {"run": f"{checkpoint}/{run_id}", "digest": gate.file_hash(directory / "gate.json"),
                      "input_digest": inputs[checkpoint], "source_digest": source}
        if attempt["status"] == "PASS":
            for step in steps[:-1]:
                index[step["id"]]["current_validation"] = validation
            if checkpoint in index and index[checkpoint].get("state") == "MERGED_VERIFIED":
                index[checkpoint]["current_validation"] = validation
            else:
                index[checkpoint] = dict(validation, state="LOCAL_PASS")
            gate.atomic_json(index_path, index)
        else:
            # Preserve history, but invalidate present validation and block successors.
            for step in execution["checkpoints"][len(steps) - 1:]:
                if step["id"] in index:
                    index[step["id"]]["state"] = "FAIL"
            gate.atomic_json(index_path, index)
        tracker(root, attempt.get("error"), attempt)
        print(f"{checkpoint}: {attempt['status']} — {directory}")
        if attempt["status"] != "PASS":
            raise gate.GateError(attempt.get("error", "Mandatory check failed"))
        return directory


if __name__ == "__main__":
    import argparse
    import os
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["active"])
    parser.add_argument("--github-output", action="store_true")
    args = parser.parse_args()
    active = load_plan(gate.ROOT)["active_checkpoint"]
    if active not in ORDER:
        raise gate.GateError("Unknown active checkpoint")
    if args.github_output:
        with Path(os.environ["GITHUB_OUTPUT"]).open("a") as output:
            output.write("id=" + active + "\n")
    print(active)
