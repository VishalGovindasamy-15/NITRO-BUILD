# Engineering runbook

M00 only. There is no studio or product release yet.

Prerequisites: Linux, Git, Make and Python 3.12.3 with venv. No third-party Python packages. Rust 1.100.1 and Node 25.5.0 are pinned for later modules. No CUDA assumption or administrator access.

```sh
make doctor
make bootstrap
make status
make gate MODULE=M00
make smoke MODULE=M00
make bench MODULE=M00
make report MODULE=M00
```

The gate runs build, lint, all registered tests, a real CLI fixture, provenance checks, two clean and two cached bootstraps, evidence validation and report sealing. `make verify` fails until every gate through M27 is MERGED_VERIFIED. `make run` is unavailable until M05. Requests for later modules fail before stage execution if predecessors are incomplete.

Preserve reports/ and its complete attempt directories, raw files, index and merge receipts. Never edit a sealed attempt. `make status` audits active hashes, expected test registry, source/environment and predecessor links. On source/environment changes rerun from M00. Local PASS does not permit advancing to M01.

On an interrupted run keep its ACTIVE directory as non-passing and rerun the same gate. OS writer locks release on process death; the lock file may remain. A stale bootstrap destination is rejected: choose a new empty destination with `python3 -m tools.gate bootstrap --destination /tmp/nitro-fresh-venv`. Do not remove user projects or models to free disk.

In the Codex workspace only, Git metadata is outside the reserved .git directory:

```sh
export GIT_DIR=/tmp/nitro-m00-checkout/.git
export GIT_WORK_TREE=/home/vishal/Projects/nitro-build
```

These paths are session-local; re-clone the authorized repository if /tmp was cleared. Ordinary clones need neither variable. Keep local progress in docs/execution-ledger.json (ignored generated state). The prior preflight blocker record is historical evidence.

CI runs on pull requests and main using pinned Actions and exact Python. Reports are uploaded even after failure, with missing uploads treated as errors. Download and preserve their artifact IDs/digests and source fingerprints before the 90-day retention expiry. Required branch check is `M00 cumulative gate`. Automatic merge must honor every review and required status. Do not change visibility, force-push, invent statuses or bypass protections.

After merge, fetch main, verify the tested source digest, rerun the full cumulative gate and record PR, merge SHA, CI URL/conclusion, integrated run digest and UTC verification in durable evidence. The verification helper validates GitHub responses before changing the module state. A copied local receipt alone is not trusted external evidence. Future modules must extend the manifest and workflow together; unimplemented suites are not silently substituted with M00 tests.

```sh
python3 -m tools.verify_merge --pr 1 --candidate-run reports/M00/REPLACE_WITH_CANDIDATE_RUN
```

Run this only after fetching both the PR head and actual merged main, checking out main and preserving the candidate attempt. The helper queries GitHub directly, requires successful PR checks and a retained CI evidence artifact, compares full trees and reruns the integrated gate. A missing permission or network connection blocks verification. Preserve the resulting receipt in access-controlled CI storage before advancing.
