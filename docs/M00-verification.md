# M00 local verification summary

The engineering baseline includes a 28-module ordered manifest, fail-closed runner, stable Make commands, CI workflow and remote merge-verification helper. No product features are implemented.

Research pins Sculta 729f70ed2d481e4f271a4d2ef160ddcc878a7669, Freefall 67d375713405aab12cea4bc5eadab121d822af71, DeskDive e80f97468190952895000d6d43c1236844648c64 and OpenBot 9d046e09c3b1087fad8852f543d9f67b4ccffbd8. The machine-readable upstream ledger is authoritative for exact revisions and audited file hashes. Product source reuse is deferred to its designated integration gates.

The 37 registered regression tests cover positive evidence, deliberate check failure, skips, zero tests, unexpected/duplicate IDs, xfails, missing/changed artifacts, source invalidation, interrupted attempts, process timeout, writer locking, unsafe artifact paths and the CI/merge boundary. Real CLI tests preserve a deliberately failed attempt and reject M02 before creating its attempt directory. Full local runs use `make gate MODULE=M00`; expected and executed counts must agree exactly.

The first test run failed because the runner did not exist. An expanded integrated regression then exposed the order-check/writer-lock bug; the runner now rejects premature modules before locking and rechecks after acquiring the lock. Failed transcripts are retained in reports/. No test was removed or acceptance threshold reduced.

Representative baseline measurements from the development run: clean bootstrap 50.96 and 57.41 ms; cached bootstrap 42.82 and 42.61 ms; each isolated environment 24,077,336 logical file bytes; runner high-water RSS 22,356 KiB. All four runs resolved Python 3.12.3 and zero third-party distributions. These are measured tooling samples on a shared host, not product performance budgets. The final candidate is rerun after this summary is added; its raw samples and source fingerprint remain outside source control in sealed reports.

CI uploads its full evidence with a source-bound run ID and artifact digest. M00 remains incomplete until required CI, automatic merge and integrated-tree verification succeed. At preflight the repository allows auto-merge but main is unprotected and has no required checks. The current connector cannot administer branch protection, and the available browser is not signed into GitHub. Configure main to require the M00 cumulative gate check without bypassing existing rules. No immediate merge or fabricated status substitutes for this requirement.

All evidence paths and resume instructions are maintained locally in docs/execution-ledger.json and reports/index.json. Physical device, voice, AI eligibility and geometry claims await their required gates.
