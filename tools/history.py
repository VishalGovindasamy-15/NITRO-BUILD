"""Recover immutable public CI evidence; never treat a Markdown snapshot as proof."""
import hashlib
import io
import json
import os
from pathlib import Path
import stat
import urllib.request
from urllib.parse import urlparse
import zipfile

from tools import gate
from tools.verify_merge import github, REPOSITORY


class SafeRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        redirected = super().redirect_request(req, fp, code, msg, headers, newurl)
        if redirected and urlparse(newurl).hostname != "api.github.com":
            redirected.remove_header("Authorization")
        return redirected


def download_artifact(artifact, destination):
    if artifact.get("expired") or not artifact.get("digest", "").startswith("sha256:"):
        raise gate.GateError("Missing or expired CI artifact digest")
    url = f"https://api.github.com/repos/{REPOSITORY}/actions/artifacts/{artifact['id']}/zip"
    request = urllib.request.Request(url, headers={"User-Agent": "NITRO-BUILD-evidence"})
    if os.environ.get("GITHUB_TOKEN"):
        request.add_header("Authorization", "Bearer " + os.environ["GITHUB_TOKEN"])
    with urllib.request.build_opener(SafeRedirect).open(request, timeout=30) as response:
        payload = response.read(32 * 1024 * 1024 + 1)
    if len(payload) > 32 * 1024 * 1024:
        raise gate.GateError("CI evidence exceeds reviewed archive bound")
    if "sha256:" + hashlib.sha256(payload).hexdigest() != artifact["digest"]:
        raise gate.GateError("Downloaded CI artifact hash differs from GitHub")
    destination.mkdir(parents=True, exist_ok=False)
    (destination / "archive.zip").write_bytes(payload)
    with zipfile.ZipFile(io.BytesIO(payload)) as archive:
        total = 0
        for info in archive.infolist():
            name = Path(info.filename)
            total += info.file_size
            if name.is_absolute() or ".." in name.parts or stat.S_ISLNK(info.external_attr >> 16) or total > 128 * 1024 * 1024:
                raise gate.GateError("Unsafe evidence ZIP")
        archive.extractall(destination / "reports")
    return destination / "reports"


def passing_artifact(run):
    data = github(f"actions/runs/{run['id']}/artifacts?per_page=100")
    artifacts = [a for a in data.get("artifacts", []) if "-evidence-" in a.get("name", "") and not a.get("expired")]
    if len(artifacts) != 1:
        raise gate.GateError("Expected one complete evidence archive for CI run")
    return artifacts[0]


def verify_archived_attempt(reports, checkpoint, source, expected):
    index = gate.read_json(reports / "index.json")
    entry = index[checkpoint]
    relative = Path(entry["run"])
    if relative.is_absolute() or ".." in relative.parts:
        raise gate.GateError("Unsafe archived attempt path")
    directory = reports / relative
    if gate.file_hash(directory / "gate.json") != entry["digest"]:
        raise gate.GateError("CI index digest mismatch")
    attempt = gate.read_json(directory / "gate.json")
    gate.require_pass(attempt)
    if attempt["source_digest"] != source:
        raise gate.GateError("Archived source does not match tested revision")
    gate.validate_result(attempt, expected, directory)
    return entry, attempt


def recover_m00():
    """Bootstrap the original historical receipt on a clean PLAN checkout."""
    import shutil
    root = gate.ROOT
    receipt = gate.read_json(root / "gates/history/M00-receipt.json")
    original = gate.read_json(root / "gates/manifest.json")
    head, merged = receipt["head_sha"], receipt["merge_sha"]
    pr = github("pulls/1")
    branch = github("branches/main")
    if not pr.get("merged") or pr["head"]["sha"] != head or pr["merge_commit_sha"] != merged or not branch.get("protected"):
        raise gate.GateError("Historical M00 merge or current protection cannot be verified")
    result = gate.run_command(["git", "merge-base", "--is-ancestor", merged, "HEAD"], root)
    if result["exit_code"]:
        raise gate.GateError("M00 merge is not an ancestor of this tree")
    result = gate.run_command(["git", "show", merged + ":gates/manifest.json"], root)
    if result["exit_code"] or json.loads(result["stdout"]) != original:
        raise gate.GateError("Frozen original manifest differs from actual M00 revision")
    compare = gate.run_command(["git", "diff", "--exit-code", head, merged, "--", "."], root)
    if compare["exit_code"]:
        raise gate.GateError("Historical candidate/merged source trees differ")
    artifacts = []
    integrated_reports = None
    for role, sha, event in [("candidate", head, "pull_request"), ("integrated", merged, "push")]:
        runs = github(f"actions/runs?head_sha={sha}&event={event}&per_page=100")["workflow_runs"]
        successful = [r for r in runs if r["conclusion"] == "success" and r["path"] == ".github/workflows/gates.yml"]
        if not successful:
            raise gate.GateError("Missing historical successful " + role + " workflow")
        run = max(successful, key=lambda r: r["id"])
        artifact = passing_artifact(run)
        archived = download_artifact(artifact, root / "reports/history" / (role + "-" + gate.uuid.uuid4().hex))
        entry, attempt = verify_archived_attempt(archived, "M00", receipt["source_digest"], original["modules"][0]["expected_tests"])
        if role == "integrated" and attempt["commit"] != merged:
            raise gate.GateError("Integrated CI did not check out the merged M00 revision")
        artifacts.append({"role": role, "run_id": run["id"], "artifact": artifact})
        if role == "integrated":
            integrated_reports = archived
    assert integrated_reports is not None
    source_index = gate.read_json(integrated_reports / "index.json")["M00"]
    destination = root / "reports" / source_index["run"]
    if not destination.exists():
        shutil.copytree(integrated_reports / source_index["run"], destination)
    receipt_path = root / "reports/merges/M00.json"
    if receipt_path.exists() and gate.read_json(receipt_path) != receipt:
        raise gate.GateError("Refusing to overwrite a different historical receipt")
    gate.atomic_json(receipt_path, receipt)
    index_path = root / "reports/index.json"
    index = gate.read_json(index_path) if index_path.exists() else {}
    if "M00" not in index:
        index["M00"] = dict(source_index, state="MERGED_VERIFIED", historical_recovery=True,
                            receipt_digest=gate.file_hash(receipt_path))
        gate.atomic_json(index_path, index)
    gate.atomic_json(root / "reports/history/M00-remote-audit.json", {"verified_utc": gate.utc(), "artifacts": artifacts,
                                                                    "receipt_digest": gate.file_hash(receipt_path)})
    print("M00 historical merge, original tests, artifacts and integrated CI verified")


def recover_predecessors(checkpoint):
    """Restore later predecessors from their actual integrated CI archives."""
    import shutil
    from tools import plan
    recover_m00()
    execution = plan.load_plan(gate.ROOT)
    for step in plan.prefix(execution, checkpoint)[:-1]:
        cp = step["id"]
        if cp == "M00":
            continue
        snapshot = gate.ROOT / "gates/history" / (cp + "-receipt.json")
        if not snapshot.is_file():
            raise gate.GateError(f"Missing prior verified snapshot for {cp}; preserve its integrated CI receipt before this PR")
        receipt = gate.read_json(snapshot)
        pr = github("pulls/" + receipt["pr_url"].rsplit("/", 1)[-1])
        if not pr.get("merged") or pr["merge_commit_sha"] != receipt["merge_sha"] or pr["head"]["sha"] != receipt["head_sha"]:
            raise gate.GateError("Prior receipt does not match actual merged PR")
        if gate.run_command(["git", "merge-base", "--is-ancestor", receipt["merge_sha"], "HEAD"], gate.ROOT)["exit_code"]:
            raise gate.GateError("Prior merge is not an ancestor")
        runs = github(f"actions/runs?head_sha={receipt['merge_sha']}&event=push&per_page=100")["workflow_runs"]
        passing = [r for r in runs if r["conclusion"] == "success" and r["path"] == ".github/workflows/gates.yml"]
        if not passing:
            raise gate.GateError("No successful integrated predecessor CI")
        archived = download_artifact(passing_artifact(max(passing, key=lambda r: r["id"])),
                                     gate.ROOT / "reports/history" / (cp + "-" + gate.uuid.uuid4().hex))
        registered = gate.run_command(["git", "show", receipt["merge_sha"] + ":gates/execution-plan.json"], gate.ROOT)
        if registered["exit_code"]:
            raise gate.GateError("Historical checkpoint registry unavailable")
        old_plan = json.loads(registered["stdout"])
        entry, attempt = verify_archived_attempt(archived, cp, receipt["source_digest"], plan.expected_tests(old_plan, cp))
        remote_receipt = gate.read_json(archived / "merges" / (cp + ".json"))
        if remote_receipt != receipt or receipt["integrated_run_digest"] != entry["digest"] or entry["state"] != "MERGED_VERIFIED":
            raise gate.GateError("Integrated artifact has no matching verified predecessor receipt")
        index_path = gate.ROOT / "reports/index.json"
        index = gate.read_json(index_path)
        destination = gate.ROOT / "reports" / entry["run"]
        if not destination.exists():
            shutil.copytree(archived / entry["run"], destination)
        gate.atomic_json(gate.ROOT / "reports/merges" / (cp + ".json"), receipt)
        if cp not in index:
            index[cp] = entry
        gate.atomic_json(index_path, index)


if __name__ == "__main__":
    recover_m00()
