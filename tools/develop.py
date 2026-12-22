"""User-authorized Phase 1 local progression; never emits merge receipts."""
import argparse
import os
from tools import gate, plan


def next_checkpoint(execution, index):
    return next((s['id'] for s in plan.prefix(execution, 'M15')
                 if index.get(s['id'], {}).get('state') not in {'LOCAL_PASS', 'CI_PASS', 'MERGED_VERIFIED'}), None)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--module', default='auto')
    args = parser.parse_args()
    if os.environ.get('GITHUB_ACTIONS'):
        raise gate.GateError('Local development command cannot authorize CI or integrated verification')
    info = gate.run_command(['git', 'branch', '--show-current'], gate.ROOT)
    if info['exit_code'] or not info['stdout'].strip() or info['stdout'].strip() in {'main', 'master'}:
        raise gate.GateError('Development requires a named non-main branch')
    execution = plan.load_plan(gate.ROOT)
    index = gate.read_json(gate.ROOT / 'reports/index.json')
    checkpoint = next_checkpoint(execution, index) if args.module == 'auto' else args.module
    if checkpoint is None:
        plan.audit_current(gate.ROOT, index, execution)
        print('Phase 1 local gates passed. Merge reconciliation and integrated verification remain pending.')
        return
    plan.run(checkpoint, development=True)


if __name__ == '__main__':
    try:
        main()
    except (gate.GateError, OSError, ValueError, KeyError) as exc:
        plan.tracker(gate.ROOT, str(exc))
        raise SystemExit('BLOCKED/FAIL: ' + str(exc)) from exc
