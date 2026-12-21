"""Run the declared checkpoint and publish genuine post-merge progress in CI."""
import os
import sys

from tools import gate, plan, history, verify_merge


def main():
    execution = plan.load_plan(gate.ROOT)
    checkpoint = execution["active_checkpoint"]
    history.recover_predecessors(checkpoint)
    gate.gate_run(checkpoint)
    if os.environ.get("GITHUB_EVENT_NAME") == "push" and os.environ.get("GITHUB_REF") == "refs/heads/main":
        merged = gate.git_info()["commit"]
        prs = verify_merge.github("pulls?state=closed&sort=updated&direction=desc&per_page=100")
        matches = [p for p in prs if p.get("merged_at") and p.get("merge_commit_sha") == merged]
        if len(matches) != 1:
            raise gate.GateError("No unique merged PR for integrated revision")
        pr = matches[0]
        runs = verify_merge.github(f"actions/runs?head_sha={pr['head']['sha']}&event=pull_request&per_page=100")["workflow_runs"]
        passing = [r for r in runs if r["path"] == ".github/workflows/gates.yml" and r["conclusion"] == "success"]
        if not passing:
            raise gate.GateError("Successful PR evidence is unavailable")
        ci = max(passing, key=lambda r: r["id"])
        artifact = history.passing_artifact(ci)
        reports = history.download_artifact(artifact, gate.ROOT / ".cache" / ("candidate-" + gate.uuid.uuid4().hex))
        entry, _ = history.verify_archived_attempt(reports, checkpoint, gate.source_fingerprint(gate.ROOT),
                                                  plan.expected_tests(execution, checkpoint))
        result = gate.run_command([sys.executable, "-m", "tools.verify_merge", "--checkpoint", checkpoint,
                                   "--pr", str(pr["number"]), "--candidate-run", str(reports / entry["run"])], gate.ROOT, 240)
        (gate.ROOT / "reports/integrated-verification.log").write_text(result["stdout"] + result["stderr"])
        if result["exit_code"]:
            raise gate.GateError("Integrated merge verification failed; see integrated-verification.log")
    print(plan.status(gate.ROOT))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (gate.GateError, OSError, ValueError, KeyError) as exc:
        plan.tracker(gate.ROOT, str(exc))
        print("BLOCKED/FAIL:", exc, file=sys.stderr)
        sys.exit(1)
