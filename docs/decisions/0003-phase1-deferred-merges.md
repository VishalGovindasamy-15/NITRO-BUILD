# Phase 1 development with deferred merges

On 2026-12-22 the user authorized continuing Phase 1 locally and pushing separate branches, deferring GitHub merge reconciliation until Phase 1 is complete. This supersedes the merge-before-development rule only through M15. It does not change the 28 modules, phased order, tests, budgets, source licensing, branch protection or final release requirements.

Use `make develop MODULE=PLAN` for the amended engineering baseline, then `make develop MODULE=M01` and each subsequent Phase 1 checkpoint in order. The command requires a named non-main local branch. Every predecessor must have passing sealed evidence; every run audits historical artifact hashes and executes the full current cumulative suite. Missing, failed or unimplemented checkpoints block. Product executors cannot be replaced by engineering tests. Local evidence links are retained separately from actual merge receipts.

The ordinary gate and merge verifier retain strict merge requirements. Local development never creates a MERGED_VERIFIED receipt, closes an original module or passes final verification. Phase 2 cannot use deferred progression. Keep distinct branches and local evidence. Reconcile reviews, required CI, merges and integrated verification after the Phase 1 demonstration; no protection bypass or forced push is authorized.
