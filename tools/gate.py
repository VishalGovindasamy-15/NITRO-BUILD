"""Fail-closed, dependency-free engineering gate. No product runtime lives here."""
import argparse
import ast
import contextlib
import datetime
import fcntl
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import resource
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import uuid
import venv


ROOT = Path(__file__).resolve().parents[1]
EXCLUDED = {".git", ".agents", ".aws", ".codex", "reports", ".build", ".cache", "target", "node_modules", "dist", "__pycache__"}


class GateError(Exception):
    """A mandatory acceptance condition is absent or non-passing."""


def utc():
    return datetime.datetime.now(datetime.timezone.utc).isoformat()


def encoded(value):
    return (json.dumps(value, sort_keys=True, indent=2, allow_nan=False) + "\n").encode()


def digest(value):
    return hashlib.sha256(encoded(value)).hexdigest()


def file_hash(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read_json(path):
    return json.loads(path.read_text())


def atomic_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    name = path.with_name(path.name + "." + uuid.uuid4().hex + ".tmp")
    try:
        with name.open("xb") as stream:
            stream.write(encoded(value))
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(name, path)
        fd = os.open(path.parent, os.O_RDONLY)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)
    finally:
        name.unlink(missing_ok=True)


@contextlib.contextmanager
def writer_lock(root):
    root.mkdir(parents=True, exist_ok=True)
    with (root / ".writer.lock").open("a") as stream:
        try:
            fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as exc:
            raise GateError("Another evidence writer is active") from exc
        try:
            yield
        finally:
            fcntl.flock(stream, fcntl.LOCK_UN)


def source_files(root):
    for directory, dirs, names in os.walk(root):
        dirs[:] = sorted(d for d in dirs if d not in EXCLUDED)
        for name in sorted(names):
            path = Path(directory) / name
            relative = path.relative_to(root)
            if (relative.parts[0] in EXCLUDED or name.endswith(".pyc")
                    or relative.as_posix() in {"docs/execution-ledger.json", "PROJECT_TRACKER.md",
                                               "docs/execution-strategy.md", "gates/manual-pages.json", "gates/original-manifest.json"}):
                continue
            if path.is_symlink():
                raise GateError(f"Source symlink requires explicit review: {relative}")
            yield path


def source_fingerprint(root):
    return digest({p.relative_to(root).as_posix(): file_hash(p) for p in source_files(root)})


def run_command(command, cwd, timeout=120):
    start = time.monotonic()
    proc = subprocess.Popen(command, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                            start_new_session=True)
    timed_out = False
    try:
        out, err = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        timed_out = True
        os.killpg(proc.pid, signal.SIGKILL)
        out, err = proc.communicate()
    return {"command": command, "exit_code": 124 if timed_out else proc.returncode,
            "stdout": out.decode(errors="replace"), "stderr": err.decode(errors="replace"),
            "stdout_bytes": len(out), "stderr_bytes": len(err), "timed_out": timed_out,
            "duration_ms": (time.monotonic() - start) * 1000}


def validate_result(result, expected, directory):
    if not expected or len(expected) != len(set(expected)):
        raise GateError("Empty or duplicate expected test registry")
    if result.get("expected") != expected:
        raise GateError("Expected registry changed")
    executed = result.get("executed", [])
    if len(executed) != len(expected) or set(executed) != set(expected):
        raise GateError("Missing, duplicate or unexpected executed test IDs")
    if any(result.get(key) for key in ("failed", "skipped", "xfail")):
        raise GateError("Failure, skip or xfail is non-passing")
    if result.get("exit_code") != 0:
        raise GateError("Nonzero test process exit")
    artifacts = result.get("artifacts", {})
    if not artifacts:
        raise GateError("No artifacts")
    for name, expected_hash in artifacts.items():
        path = directory / name
        if Path(name).is_absolute() or ".." in Path(name).parts or name == "gate.json":
            raise GateError("Unsafe or self-referential artifact")
        if any(p.is_symlink() for p in [path, *path.parents]) or not path.is_file():
            raise GateError(f"Artifact missing or symlink: {name}")
        if file_hash(path) != expected_hash:
            raise GateError(f"Stale artifact hash: {name}")
    for metric in result.get("metrics", []):
        value = metric.get("value")
        if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value):
            raise GateError("Nonfinite or nonnumeric metric")
        if not metric.get("unit") or not metric.get("quantile"):
            raise GateError("Metric unit and quantile required")
        threshold = metric.get("threshold")
        comparator = metric.get("comparator")
        if threshold is None:
            passed = comparator == "observed"
        elif not isinstance(threshold, (int, float)) or not math.isfinite(threshold):
            passed = False
        elif comparator == "<=":
            passed = value <= threshold
        elif comparator == "==":
            passed = value == threshold
        elif comparator == ">=":
            passed = value >= threshold
        else:
            passed = False
        if not passed or metric.get("pass") is not True:
            raise GateError(f"Metric failed: {metric.get('name')}")


def require_pass(attempt):
    if attempt.get("status") != "PASS":
        raise GateError("Attempt is not sealed PASS")


def validate_merge_receipt(receipt, source):
    required = ["pr_url", "merge_sha", "ci_url", "integrated_run_digest", "verified_utc"]
    if (receipt.get("state") != "MERGED_VERIFIED" or receipt.get("ci_conclusion") != "success"
            or receipt.get("source_digest") != source or not all(receipt.get(k) for k in required)):
        raise GateError("Missing successful CI, merge or matching integrated verification")


def precheck(module, manifest, index):
    if (manifest.get("schema_version") == 2 or (ROOT / "gates/execution-plan.json").is_file()):
        from tools import plan
        return plan.precheck(module, plan.load_plan(ROOT), index)
    ids = [m["id"] for m in manifest["modules"]]
    if module not in ids:
        raise GateError(f"Unknown module {module}")
    for previous in ids[:ids.index(module)]:
        if index.get(previous, {}).get("state") != "MERGED_VERIFIED":
            raise GateError(f"Cannot run {module}: {previous} is not MERGED_VERIFIED")


def audit_chain(root, index, source, environment=None):
    manifest_path = root / "gates/manifest.json"
    if manifest_path.exists() and (read_json(manifest_path).get("schema_version") == 2 or (root / "gates/execution-plan.json").is_file()):
        from tools import plan
        return plan.audit_current(root, index, plan.load_plan(root))
    previous = None
    for module, entry in sorted(index.items()):
        relative = Path(entry["run"])
        if relative.is_absolute() or ".." in relative.parts or relative.parts[0] != module:
            raise GateError("Invalid indexed attempt path")
        directory = root / "reports" / relative
        path = directory / "gate.json"
        if not path.is_file() or file_hash(path) != entry["digest"]:
            raise GateError(f"Missing or altered evidence for {module}")
        attempt = read_json(path)
        require_pass(attempt)
        if attempt["source_digest"] != source or attempt["previous_evidence_digest"] != previous:
            raise GateError(f"Source or predecessor evidence changed at {module}; invalidate successors")
        if environment and attempt["environment_id"] != environment:
            raise GateError(f"Environment changed at {module}; rerun from M00")
        manifest_path = root / "gates/manifest.json"
        if not manifest_path.is_file():
            raise GateError("Missing authoritative test registry")
        active = next(m for m in read_json(manifest_path)["modules"] if m["id"] == module)
        validate_result(attempt, active["expected_tests"], directory)
        required_artifacts = {"raw/" + name + ".json" for name in active["checks"]}
        if not required_artifacts.issubset(attempt["artifacts"]):
            raise GateError("Required stage artifacts missing")
        if entry.get("state") == "MERGED_VERIFIED":
            receipt = read_json(root / "reports" / "merges" / (module + ".json"))
            validate_merge_receipt(receipt, source)
            if receipt["integrated_run_digest"] != entry["digest"]:
                raise GateError("Merge receipt does not certify the indexed integrated run")
        previous = entry["digest"]


def environment_identity():
    return {"python": platform.python_version(), "executable": sys.executable,
            "os": platform.platform(), "machine": platform.machine(),
            "cpu_count": os.cpu_count(), "cpu": platform.processor(),
            "path_tools": {name: shutil.which(name) for name in ("git", "make", "rustc", "cargo", "node", "npm")}}


def doctor():
    data = environment_identity()
    data["disk"] = dict(zip(("total", "used", "free"), shutil.disk_usage(ROOT)))
    commands = [["git", "status", "--short"], ["free", "-h"], ["rustc", "-Vv"],
                ["cargo", "--version"], ["node", "--version"], ["npm", "--version"], ["nvidia-smi"]]
    data["probes"] = []
    for command in commands:
        try:
            data["probes"].append(run_command(command, ROOT, 15))
        except OSError as exc:
            data["probes"].append({"command": command, "exit_code": 127, "error": str(exc)})
    data["providers"] = "Not configured; M00 performs no inference and no paid requests"
    data["gpu_probe"] = "Informational; no CUDA assumption"
    return data


def bootstrap(destination):
    lock = read_json(ROOT / "gates/dependencies.lock.json")
    if platform.python_version() != lock["python"]:
        raise GateError(f"Python {lock['python']} required; found {platform.python_version()}")
    if lock["dependencies"] != []:
        raise GateError("M00 accepts only the reviewed empty standard-library dependency set")
    destination = destination.resolve()
    marker = destination / "resolution.json"
    if destination.exists() and any(destination.iterdir()):
        if not marker.is_file() or read_json(marker).get("lock_digest") != file_hash(ROOT / "gates/dependencies.lock.json"):
            raise GateError("Unrecognized or stale bootstrap destination; use a fresh directory")
    else:
        venv.EnvBuilder(with_pip=False, symlinks=False).create(destination)
    python = destination / "bin/python"
    result = run_command([str(python), "-I", "-c",
                          "import importlib.metadata,json,platform; print(json.dumps({'python':platform.python_version(),'dependencies':sorted((d.metadata['Name'],d.version) for d in importlib.metadata.distributions())}))"], ROOT)
    if result["exit_code"]:
        raise GateError("Bootstrap interpreter verification failed")
    resolution = json.loads(result["stdout"])
    if resolution != {"python": lock["python"], "dependencies": []}:
        raise GateError("Unexpected resolved dependency set")
    resolution["lock_digest"] = file_hash(ROOT / "gates/dependencies.lock.json")
    atomic_json(marker, resolution)
    return resolution


def metric(name, value, unit, threshold=None, comparator="observed"):
    return {"name": name, "value": value, "unit": unit, "quantile": "single",
            "threshold": threshold, "comparator": comparator, "pass": True}


def benchmark():
    samples = []
    resolutions = []
    # Two independent clean environments, each followed by its cached bootstrap.
    for repeat in range(2):
        with tempfile.TemporaryDirectory(prefix="nitro-bootstrap-") as directory:
            target = Path(directory) / "venv"
            for mode in ("clean", "cached"):
                started = time.perf_counter()
                resolution = bootstrap(target)
                elapsed = (time.perf_counter() - started) * 1000
                disk = sum(p.stat().st_size for p in target.rglob("*") if p.is_file())
                resolutions.append(resolution)
                samples.append({"repeat": repeat + 1, "mode": mode, "elapsed_ms": elapsed,
                                "disk_bytes": disk, "resolution": resolution,
                                "runner_max_rss_kib": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
                                "children_max_rss_kib": resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss})
    if not all(r == resolutions[0] for r in resolutions):
        raise GateError("Clean/cached dependencies differ")
    metrics = [metric("bootstrap_successful_samples", len(samples), "count", 4, "==")]
    for sample in samples:
        prefix = f"bootstrap_{sample['mode']}_{sample['repeat']}"
        metrics.extend([metric(prefix + "_time", sample["elapsed_ms"], "ms"),
                        metric(prefix + "_disk", sample["disk_bytes"], "bytes"),
                        metric(prefix + "_runner_peak", sample["runner_max_rss_kib"], "KiB")])
    return {"samples": samples, "metrics": metrics, "notes": "M00 baseline; no product latency claim or arbitrary performance threshold. RSS is process high-water mark; caches and OS page cache are not flushed."}


def validate_manifest(manifest):
    if (manifest.get("schema_version") == 2 or (ROOT / "gates/execution-plan.json").is_file()):
        from tools import plan
        return plan.validate(plan.load_plan(ROOT), manifest, read_json(ROOT / "gates/coverage.json"), ROOT)
    if manifest.get("schema_version") != 1 or [m["id"] for m in manifest["modules"]] != [f"M{i:02}" for i in range(28)]:
        raise GateError("Ordered versioned 28-module manifest required")
    for module in manifest["modules"]:
        if not module["requirements"] or module["dependency_paths"] != ["**"]:
            raise GateError("Missing requirements or conservative dependency map")
    active = manifest["modules"][0]
    if set(active["checks"]) != {"build", "lint", "tests", "smoke", "benchmark", "provenance"}:
        raise GateError("M00 required stage inventory changed")


def build():
    result = {}
    for path in source_files(ROOT):
        if path.suffix == ".py":
            source = path.read_text()
            compile(source, str(path), "exec")
            result[str(path.relative_to(ROOT))] = file_hash(path)
    return {"compiled": result, "kind": "standard-library CLI compile; no product binary at M00"}


def lint():
    for path in source_files(ROOT):
        if path.suffix in {".py", ".json", ".md", ".yml"} or path.name in {"Makefile", ".gitignore"}:
            value = path.read_text()
            if value and not value.endswith("\n"):
                raise GateError(f"Missing final newline: {path}")
            if any(line.rstrip() != line for line in value.splitlines()):
                raise GateError(f"Trailing whitespace: {path}")
            if any(line.startswith(("<<<<<<< ", "=======", ">>>>>>> ")) for line in value.splitlines()):
                raise GateError(f"Merge conflict marker: {path}")
            if path.suffix == ".json":
                read_json(path)
            if path.suffix == ".py":
                ast.parse(value, filename=str(path))
    validate_manifest(read_json(ROOT / "gates/manifest.json"))
    return {"checks": ["Python AST", "JSON parse", "whitespace", "conflict markers", "manifest"], "status": "PASS"}


def provenance():
    ledger = read_json(ROOT / "gates/upstreams.lock.json")
    if {u["name"] for u in ledger["upstreams"]} != {"sculta", "freefall", "deskdive", "openbot"}:
        raise GateError("Four pinned upstreams required")
    for upstream in ledger["upstreams"]:
        if len(upstream["commit"]) != 40 or not upstream["license"] or not upstream["files"]:
            raise GateError("Unpinned source or missing license audit")
        if upstream["copied_files"] or upstream["modifications"]:
            raise GateError("M00 must contain no unaudited product source copies")
    for path in ("docs/decisions/0001-m00-baseline.md", "docs/provider-research.md", "docs/runbook.md"):
        if not (ROOT / path).is_file():
            raise GateError(f"Missing research artifact: {path}")
    return {"upstreams": ledger, "product_source_copied": False}


def smoke():
    fixture = read_json(ROOT / "fixtures/positive.json")
    if fixture.get("case") != "M00-positive":
        raise GateError("Positive fixture missing")
    return {"fixture": fixture, "result": "M00-positive", "product_server": "Not implemented before M05"}


def git_info():
    def probe(*args):
        value = run_command(["git", *args], ROOT)
        if value["exit_code"]:
            raise GateError("Git checkout required; " + value["stderr"].strip())
        return value["stdout"].strip()
    return {"commit": probe("rev-parse", "HEAD"),
            "dirty_diff_hash": digest({"diff": probe("diff", "HEAD", "--", ".", ":(exclude)reports"),
                                       "untracked": probe("ls-files", "--others", "--exclude-standard")})}


def gate_run(module):
    manifest = read_json(ROOT / "gates/manifest.json")
    if (manifest.get("schema_version") == 2 or (ROOT / "gates/execution-plan.json").is_file()):
        from tools import plan
        return plan.run(module)
    validate_manifest(manifest)
    index_path = ROOT / "reports/index.json"
    precheck(module, manifest, read_json(index_path) if index_path.exists() else {})
    with writer_lock(ROOT / "reports"):
        index = read_json(index_path) if index_path.exists() else {}
        # Reject jumping ahead BEFORE commands, reports or mutations for that module.
        precheck(module, manifest, index)
        identity = environment_identity()
        source = source_fingerprint(ROOT)
        environment_id = digest(identity)
        if module != "M00":
            audit_chain(ROOT, index, source, environment_id)
        active = next(m for m in manifest["modules"] if m["id"] == module)
        if not active["implemented"]:
            raise GateError(f"{module} has no implementation or registered acceptance suite")
        run_id = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%S") + "-" + uuid.uuid4().hex[:10]
        directory = ROOT / "reports" / module / run_id
        raw = directory / "raw"
        raw.mkdir(parents=True)
        attempt = {"schema_version": 1, "module": module, "run_id": run_id, "started_utc": utc(),
                   "status": "ACTIVE", "source_digest": source, "environment_id": environment_id,
                   "previous_evidence_digest": None, "command": ["make", "gate", "MODULE=" + module],
                   "expected": active["expected_tests"], "executed": [], "failed": [], "skipped": [],
                   "xfail": [], "exit_code": 1, "artifacts": {}, "metrics": []}
        atomic_json(directory / "gate.json", attempt)
        try:
            attempt.update(git_info())
            atomic_json(raw / "environment.json", {"identity": identity, "doctor": doctor()})
            for name, function in [("build", build), ("lint", lint), ("smoke", smoke), ("provenance", provenance)]:
                started = time.perf_counter()
                atomic_json(raw / (name + ".json"), {"command": f"tools.gate.{name}()", "exit_code": 0,
                                                       "result": function(), "duration_ms": (time.perf_counter() - started) * 1000})
            tests_path = raw / "tests.json"
            command = [sys.executable, "-m", "tools.test_runner", "--output", str(tests_path)]
            command_result = run_command(command, ROOT)
            atomic_json(raw / "test-command.json", command_result)
            (raw / "tests.log").write_text(command_result["stdout"] + command_result["stderr"])
            if not tests_path.is_file():
                raise GateError("Test result artifact missing")
            test_result = read_json(tests_path)
            for field in ("executed", "failed", "skipped", "xfail"):
                attempt[field] = test_result[field]
            attempt["exit_code"] = command_result["exit_code"]
            if test_result["expected"] != attempt["expected"]:
                raise GateError("Discovered test registry differs")
            measured = benchmark()
            atomic_json(raw / "benchmark.json", measured)
            attempt["metrics"] = measured["metrics"]
            if source_fingerprint(ROOT) != source:
                raise GateError("Source changed during gate")
            attempt["artifacts"] = {p.relative_to(directory).as_posix(): file_hash(p) for p in raw.rglob("*") if p.is_file()}
            validate_result(attempt, active["expected_tests"], directory)
            attempt["status"] = "PASS"
        except (GateError, OSError, ValueError, KeyError) as exc:
            attempt["status"] = "FAIL"
            attempt["error"] = str(exc)
            attempt["exit_code"] = 1
        attempt["ended_utc"] = utc()
        report = (f"# {module} {attempt['status']}\n\nRun: {run_id}\n\n"
                  f"Source: {source}\n\nExpected: {len(attempt['expected'])}; executed: {len(attempt['executed'])}; "
                  f"failed: {len(attempt['failed'])}; skipped: {len(attempt['skipped'])}.\n\n"
                  f"{attempt.get('error', 'All registered local checks passed. Merge verification remains separate.')}\n\n"
                  "Research and decisions: docs/decisions/0001-m00-baseline.md. "
                  "Raw commands, environment and bootstrap samples: raw/. "
                  "M00 measures engineering tooling only; no geometry, voice or product performance is claimed.\n")
        (directory / "report.md").write_text(report)
        attempt["artifacts"] = {p.relative_to(directory).as_posix(): file_hash(p) for p in directory.rglob("*")
                                if p.is_file() and p.name != "gate.json"}
        atomic_json(directory / "gate.json", attempt)
        if attempt["status"] == "PASS":
            # Re-running earliest gate conservatively invalidates every successor.
            index = {key: value for key, value in index.items() if key < module}
            index[module] = {"run": f"{module}/{run_id}", "digest": file_hash(directory / "gate.json"),
                             "state": "LOCAL_PASS", "source_digest": source}
            atomic_json(index_path, index)
        else:
            atomic_json(index_path, {key: value for key, value in index.items() if key < module})
        print(f"{module}: {attempt['status']} — {directory}")
        if attempt["status"] != "PASS":
            raise GateError(attempt.get("error", "Mandatory check failed"))
        return directory


def status(complete=False):
    manifest = read_json(ROOT / "gates/manifest.json")
    if (manifest.get("schema_version") == 2 or (ROOT / "gates/execution-plan.json").is_file()):
        from tools import plan
        return plan.status(ROOT, complete)
    index_path = ROOT / "reports/index.json"
    index = read_json(index_path) if index_path.exists() else {}
    audit_chain(ROOT, index, source_fingerprint(ROOT), digest(environment_identity()))
    for module in manifest["modules"]:
        state = index.get(module["id"], {}).get("state", "NOT_RUN")
        if state != "MERGED_VERIFIED":
            text = f"{module['id']}: {state}; earliest incomplete gate"
            if complete:
                raise GateError(text)
            return text
    return "All 28 modules MERGED_VERIFIED"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["doctor", "bootstrap", "status", "gate", "run", "smoke", "bench", "report", "verify", "build", "lint", "tracker"])
    parser.add_argument("--module", default="auto")
    parser.add_argument("--destination", type=Path, default=ROOT / ".build/venv")
    args = parser.parse_args()
    from tools import plan
    try:
        phased = (read_json(ROOT / "gates/manifest.json").get("schema_version") == 2 or (ROOT / "gates/execution-plan.json").is_file())
        if args.module == "auto":
            from tools import plan
            index = read_json(ROOT / "reports/index.json") if (ROOT / "reports/index.json").exists() else {}
            args.module = next((s["id"] for s in plan.load_plan(ROOT)["checkpoints"] if index.get(s["id"], {}).get("state") != "MERGED_VERIFIED"), "M27") if phased else "M00"
        if args.action == "gate":
            gate_run(args.module)
        elif args.action == "run" and phased and any(s["id"] == "M05A" and s["implemented"] for s in plan.load_plan(ROOT)["checkpoints"]):
            from tools import m05a
            m05a.launch()
        elif args.action == "tracker":
            from tools import plan
            print(plan.tracker(ROOT))
        elif args.action in {"status", "verify"}:
            print(status(complete=args.action == "verify"))
        elif args.action == "bootstrap":
            print(json.dumps(bootstrap(args.destination), indent=2))
        elif args.action in {"doctor", "build", "lint"}:
            print(json.dumps(globals()[args.action](), indent=2))
        elif args.action in {"smoke", "bench"}:
            if args.module not in {"M00", "PLAN"}:
                raise GateError("Module command is unavailable before its verified implementation")
            print(json.dumps(smoke() if args.action == "smoke" else benchmark(), indent=2))
        elif args.action == "report":
            status()
            entry = read_json(ROOT / "reports/index.json").get(args.module)
            if not entry:
                raise GateError("No passing report for module")
            print((ROOT / "reports" / entry["run"] / "report.md").read_text())
        else:
            raise GateError("Studio launch is delivered at M05")
    except (GateError, OSError, ValueError, KeyError) as exc:
        print(f"BLOCKED/FAIL: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
