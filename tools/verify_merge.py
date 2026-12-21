"""Verify a real GitHub merge and integrated rerun; never create status checks."""
import argparse
import json
import os
import sys
import urllib.request

from tools import gate


REPOSITORY = "VishalGovindasamy-15/NITRO-BUILD"


def github(path):
    request = urllib.request.Request("https://api.github.com/repos/" + REPOSITORY + "/" + path,
                                     headers={"Accept": "application/vnd.github+json", "User-Agent": "NITRO-BUILD-M00-verifier"})
    # A key, when supplied by CI, is never serialized or printed.
    if os.environ.get("GITHUB_TOKEN"):
        request.add_header("Authorization", "Bearer " + os.environ["GITHUB_TOKEN"])
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response)


def validate_remote(pr, branch, checks, workflows, artifacts, head_sha, merge_sha):
    if not (pr.get("merged") is True and pr.get("merge_commit_sha") == merge_sha
            and pr.get("head", {}).get("sha") == head_sha
            and pr.get("base", {}).get("ref") == "main"
            and pr.get("base", {}).get("repo", {}).get("full_name") == REPOSITORY
            and pr.get("head", {}).get("repo", {}).get("full_name") == REPOSITORY):
        raise gate.GateError("PR is not a verified merge of the tested repository head")
    if branch.get("commit", {}).get("sha") != merge_sha or branch.get("protected") is not True:
        raise gate.GateError("Default branch moved or required branch protection is absent")
    runs = checks.get("check_runs", [])
    if checks.get("total_count") != len(runs) or not runs:
        raise gate.GateError("Missing or paginated check results")
    named = [r for r in runs if r.get("name") == "M00 cumulative gate"]
    if not named or not all(r.get("status") == "completed" and r.get("conclusion") == "success"
                            and r.get("app", {}).get("slug") == "github-actions" for r in runs):
        raise gate.GateError("Missing gate, incomplete check, skipped or failed CI")
    matched = [r for r in workflows.get("workflow_runs", [])
               if r.get("head_sha") == head_sha and r.get("path") == ".github/workflows/gates.yml"
               and r.get("status") == "completed" and r.get("conclusion") == "success"
               and r.get("event") == "pull_request"]
    if not matched:
        raise gate.GateError("No successful source-bound PR gate workflow")
    run = max(matched, key=lambda r: r["id"])
    evidence = [a for a in artifacts.get("artifacts", [])
                if a.get("name", "").startswith("M00-evidence-") and not a.get("expired")
                and a.get("workflow_run", {}).get("id", run["id"]) == run["id"]
                and a.get("digest") and a.get("size_in_bytes", 0) > 0]
    if not evidence:
        raise gate.GateError("Missing durable CI evidence artifact or digest")
    return run, evidence


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--pr", required=True, type=int)
    parser.add_argument("--candidate-run", required=True, type=gate.Path)
    args = parser.parse_args()
    try:
        candidate = gate.read_json(args.candidate_run / "gate.json")
        gate.require_pass(candidate)
        source = gate.source_fingerprint(gate.ROOT)
        if candidate["source_digest"] != source:
            raise gate.GateError("Candidate source differs from current integrated tree")
        pr = github(f"pulls/{args.pr}")
        merge_sha = pr.get("merge_commit_sha")
        head_sha = pr.get("head", {}).get("sha")
        if not pr.get("merged") or gate.git_info()["commit"] != merge_sha:
            raise gate.GateError("Fetch and check out the actual merged default-branch revision first")
        # Compare full source trees, not merely a commit message or local receipt.
        compare = gate.run_command(["git", "diff", "--exit-code", head_sha, merge_sha, "--", "."], gate.ROOT)
        if compare["exit_code"]:
            raise gate.GateError("Integrated tree differs from tested PR source; retest the updated candidate")
        branch = github("branches/main")
        checks = github(f"commits/{head_sha}/check-runs?per_page=100")
        workflows = github(f"actions/runs?head_sha={head_sha}&per_page=100")
        matching = [r for r in workflows.get("workflow_runs", []) if r.get("path") == ".github/workflows/gates.yml"
                    and r.get("event") == "pull_request" and r.get("conclusion") == "success"]
        if not matching:
            raise gate.GateError("No successful PR workflow")
        run_id = max(matching, key=lambda r: r["id"])["id"]
        artifacts = github(f"actions/runs/{run_id}/artifacts?per_page=100")
        ci, evidence = validate_remote(pr, branch, checks, workflows, artifacts, head_sha, merge_sha)
        integrated = gate.gate_run("M00")
        with gate.writer_lock(gate.ROOT / "reports"):
            index_path = gate.ROOT / "reports/index.json"
            index = gate.read_json(index_path)
            receipt = {"state": "MERGED_VERIFIED", "source_digest": source, "pr_url": pr["html_url"],
                       "merge_sha": merge_sha, "head_sha": head_sha, "ci_url": ci["html_url"],
                       "ci_conclusion": "success", "integrated_run_digest": gate.file_hash(integrated / "gate.json"),
                       "verified_utc": gate.utc(), "ci_artifacts": evidence,
                       "remote_evidence": {"pr": pr, "branch": branch, "checks": checks, "workflows": workflows}}
            gate.validate_merge_receipt(receipt, source)
            gate.atomic_json(gate.ROOT / "reports/merges/M00.json", receipt)
            index["M00"]["state"] = "MERGED_VERIFIED"
            gate.atomic_json(index_path, index)
        print("M00 MERGED_VERIFIED; preserve reports/merges/M00.json in trusted durable storage")
    except (gate.GateError, OSError, ValueError, KeyError) as exc:
        print(f"BLOCKED/FAIL: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
