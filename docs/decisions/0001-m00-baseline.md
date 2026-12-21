# M00: reproducible engineering baseline

Scope: manual V2 pages 2, 3, 20, 21 and 37. No product features ship in M00.

## Inventory and selected implementation

The official repository was empty. An authorized README-only baseline establishes main. Module work starts on module/M00-baseline. Initial local preflight records are retained outside source control in reports/M00/preflight. The Codex workspace reserves a read-only .git directory; local Git metadata lives in /tmp/nitro-m00-checkout/.git, selected through GIT_DIR and GIT_WORK_TREE. CI uses an ordinary checkout. No reserved directory is modified.

Use Python 3.12.3 standard-library unittest, venv, subprocess, fcntl and atomic filesystem operations for the engineering runner. This follows the manual's small standard-library wrapper option and is not a Python application server. Compare: adopting a larger task orchestrator would add installation, plugin and lock maintenance without providing the required evidence/merge semantics. Shell-only orchestration would need custom JSON handling and fragile error propagation. A small owned runner is the lowest dependency solution; reuse the standard-library implementations for test discovery, process supervision and isolation.

M00 locks an empty third-party dependency set. Bootstrap creates a real isolated environment without pip and verifies installed distribution metadata. Two independent clean environments and their cached repeats must all resolve Python 3.12.3 and zero third-party distributions. This certifies the tooling baseline only. Product dependency locks and real upstream builds arrive with their modules. Pin Rust 1.100.1, Node 25.5.0 and npm 11.8.0 for later integration; no Cargo or web workspace exists at M00, so their application checks are not yet registered. Sculta minimum Rust is 1.82, DeskDive 1.89 and OpenBot desktop 1.90, below the selected toolchain.

## Upstream comparison

Exact commits, audited paths and file hashes are in gates/upstreams.lock.json. These are research checkouts, not bundled dependencies. No upstream product code or model is copied in M00.

| Upstream | Reuse candidate | Patch cost and excluded coupling | Replacement cost / decision |
| --- | --- | --- | --- |
| Sculta, GPL-3.0-or-later | sculta-core and sculta-lang; typed eval_script_with_unit_typed and Scene::with_transaction; upstream rollback/unit tests | Adapter, deterministic mesh oracle, native/WASM feature checks; exclude CLI, MCP, print, CAD and server transport from baseline | New geometry kernel is much greater correctness and maintenance cost. Select the libraries for M01 subject to distribution rights. Publication of a combined work remains blocked until GPL obligations and project licensing are resolved. |
| Freefall, MIT | EarlyTranscriber.feed/take/cancel pause and invalidation scheduling; local decision concepts | Port scheduling and relevant tests to Rust; exclude Python app, OS control, MCP and screen targeting. Pause-triggered transcription is not uninterrupted streaming ASR. | Small scheduling port costs less than adopting the full Python agent or inventing invalidation behavior. Implement only at the speech gate. |
| DeskDive, MIT OR Apache-2.0 | models/brain/ollama.rs absorb/usage; speech/openai.rs bounded WAV segmentation and cancellation | Emit incremental content before aggregation; separate transport, model errors and usage. Exclude tray, overlays, recording and desktop-control dependencies. | Port the smallest eligible functions and tests at AI/speech gates. Replacing the full native application is unnecessary; fresh transports would duplicate tested framing/error behavior. |
| OpenBot app, MIT | desktop/src-tauri/src/chatgpt_sign_in.rs, loopback_redirect.rs, provider_oauth.rs and chatgpt_sign_in_tests.rs | Separate loopback registration and credential storage from Tauri/installation state. Register NITRO BUILD itself. Trace refresh/revoke/usage paths before M11; do not copy app-specific provider IDs. | Direct eligible source ports may reduce authentication work, but native/browser/mobile eligibility is separate. Exclude OpenBot runtime, agents, bridges and separately licensed Intelligence services. No eligibility claimed from a product guide. |

Costs are qualitative engineering assessments, not fabricated hour estimates. All four repositories were fetched and selected files read. None was compiled or certified together; applicable upstream suites are mandatory at integration gates.

## Gate and evidence design

The versioned manifest preserves all 28 module acceptance sections and cross-cutting page references. Only M00 is implemented and has a registered suite. All source paths conservatively affect every module; uncertain impact invalidates from M00. This costs extra reruns but avoids under-invalidation. Generated reports, caches and the local progress ledger are excluded from fingerprints. Fixtures, locks, CI, docs and gate code are included. Environment changes also invalidate local evidence.

Each attempt gets a unique directory and initial ACTIVE record. A single OS lock prevents competing writers. All logs are retained without truncation by the runner, including process exit and timeout data. Discovery and executed IDs must equal the frozen registry exactly. Skips, xfails, empty suites, threshold failures, missing artifacts and digest changes fail closed. A report and artifact map are sealed before atomically updating the index. Gate files never hash themselves. Failure removes the current and later entries from the active index while retaining every attempt.

PASS is local only. CI repeats bootstrap and the full gate on a clean checkout and preserves reports in access-controlled GitHub Actions artifacts for 90 days. Archive or renew evidence before expiry; expired evidence is non-passing. Secrets and physical recordings never enter public reports. Artifact immutability and repository access controls, not a locally editable index, provide the remote trust boundary. M00 contains only original engineering tooling and audit metadata; final product license remains undecided.

Required check: M00 cumulative gate. Preserve all existing repository rules and review requirements. Do not enable immediate merge to bypass missing protection. Auto-merge is enabled at repository level; protection visibility is restricted for the current connector, so actual PR auto-merge and required-check enforcement must still be proven. M00 cannot become MERGED_VERIFIED until CI, automatic merge and an integrated-tree rerun are independently verified and recorded externally.

## Known limits

Linux is the current engineering runner target (fcntl, process groups and venv bin layout). Product portability remains a later acceptance obligation. M00 baseline timings include shared-host load and use process high-water RSS; they are not isolated cold OS-cache measurements. The GPU probe currently fails to reach the driver. Actual device/microphone, eligible-plan, local-model and AR evidence are not available or claimed at this gate.
