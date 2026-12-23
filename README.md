# NITRO BUILD

Voice-first AI for layered 3D creation.

See the [local voice and provider preview](docs/local-voice-preview.md) for the experimental editor and setup instructions.

The project license is undecided. Upstream rights must be audited before reuse.

M00 provides the ordered gate manifest, standard-library CLI runner, regression tests, pinned upstream audit and CI. Start with `make doctor`, `make bootstrap` and `make gate MODULE=M00` using Python 3.12.3 on Linux. See [the engineering runbook](docs/runbook.md) and [baseline decisions](docs/decisions/0001-m00-baseline.md).

Local PASS is separate from MERGED_VERIFIED. `make status` reports the earliest incomplete or invalid gate.

The P1 amendment schedules five phases, beginning with the continuous voice/streaming 3D demo. All 28 original modules remain mandatory; four have A/B acceptance checkpoints and PLAN is a separate maintenance checkpoint. Use `make tracker` for the generated progress view and see [the execution strategy](docs/phased-execution.md).
