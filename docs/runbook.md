# Engineering runbook

## Current Phase 1 development authorization

The 2026-12-22 user amendment defers merges until Phase 1 completes. See docs/decisions/0003-phase1-deferred-merges.md. Use `make develop MODULE=PLAN` and subsequent Phase 1 checkpoints sequentially on separate branches. `make gate`, integrated verification and final release remain strict. The original merge-before-development instructions below remain applicable to reconciliation and later phases.

## P1 scheduling amendment

M00's original merged revision and receipt are retained. The approved strategy in docs/phased-execution.md changes scheduling only. The versioned execution plan in gates/execution-plan.json defines the exact phased prefix and predecessor edges; the original 28-module requirements remain in gates/manifest.json and the frozen original baseline manifest. See docs/requirement-coverage.md for named scheduled tests and split ownership.

```sh
make tracker
make status
make gate MODULE=PLAN
make report MODULE=PLAN
make verify
```

`make gate` defaults to the earliest checkpoint lacking a verified merge. A request to jump ahead fails before running a stage. The active engineering gate executes all cumulative registered tests; future product tests are explicitly scheduled and cannot count as executions. Only M00 and PLAN have executors at this amendment. All product build, upstream, browser, provider and physical-device tests must be registered at their implementation checkpoint; engineering fixtures cannot substitute for them.

Historical receipts and current-code revalidation are separate. Preserve reports/merges/, receipt-history/, all attempts and the index. Source, test, lock, fixture, gate, declared dependency or environment changes can make current evidence stale. Rerun the cumulative checkpoint to recheck affected predecessors. Unknown dependencies must be declared or conservatively invalidated; unrelated work does not require merging unchanged modules again. Both halves of every split module must be MERGED_VERIFIED. Final verification cannot pass before all 28 originals and PLAN close.

The root PROJECT_TRACKER.md is generated and ignored; attempts, make status, make tracker and merge verification refresh it. Its artifact copy is reports/PROJECT_TRACKER.md. Never edit the view to authorize advancement. Commit the last verified snapshot and receipt in the next PR, not the current run's generated progress. CI restores earlier proof from source-bound GitHub artifacts; a missing/expired/mismatched artifact blocks. Archive the access-controlled evidence before 90-day expiry.

CI keeps `M00 cumulative gate` as the required status context. It reads active_checkpoint from the versioned plan, restores genuine predecessor evidence, builds/tests/audits and uploads all reports. A push of an actual merged PR to main additionally retrieves the successful PR candidate artifact and runs the integrated verifier. A failure blocks the main workflow and no verified receipt is emitted. Do not weaken protections or manually manufacture CI statuses.

For local post-merge verification use the actual recovered candidate directory:

```sh
python3 -m tools.verify_merge --checkpoint PLAN --pr PR_NUMBER --candidate-run ACTUAL_RECOVERED_RUN_DIRECTORY
```

The placeholders above are documentation only; never execute them unchanged. Fetch both tested head and actual main, check out the integrated tree in a worktree, validate downloaded artifact digests, then run the command with real values. An integrated rerun must match the tested source tree, all required checks and retained CI artifacts. The historical M00 verifier remains available at its frozen original revision for auditing its original receipt.

The instructions below document the original M00 baseline; P1 replaces only their numeric ordering and all-source fingerprint policy.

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
export GIT_DIR=/home/vishal/Projects/nitro-build/.build/repository.git
export GIT_WORK_TREE=/home/vishal/Projects/nitro-build
```

These paths are session-local; re-clone the authorized repository if /tmp was cleared. Ordinary clones need neither variable. Keep local progress in docs/execution-ledger.json (ignored generated state). The prior preflight blocker record is historical evidence.

CI runs on pull requests and main using pinned Actions and exact Python. Reports are uploaded even after failure, with missing uploads treated as errors. Download and preserve their artifact IDs/digests and source fingerprints before the 90-day retention expiry. Required branch check is `M00 cumulative gate`. Automatic merge must honor every review and required status. Do not change visibility, force-push, invent statuses or bypass protections.

After merge, fetch main, verify the tested source digest, rerun the full cumulative gate and record PR, merge SHA, CI URL/conclusion, integrated run digest and UTC verification in durable evidence. The verification helper validates GitHub responses before changing the module state. A copied local receipt alone is not trusted external evidence. Future modules must extend the manifest and workflow together; unimplemented suites are not silently substituted with M00 tests.

```sh
python3 -m tools.verify_merge --pr 1 --candidate-run reports/M00/REPLACE_WITH_CANDIDATE_RUN
```

Run this only after fetching both the PR head and actual merged main, checking out main and preserving the candidate attempt. The helper queries GitHub directly, requires successful PR checks and a retained CI evidence artifact, compares full trees and reruns the integrated gate. A missing permission or network connection blocks verification. Preserve the resulting receipt in access-controlled CI storage before advancing.
