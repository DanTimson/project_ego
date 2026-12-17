#!/usr/bin/env python3
"""Owner-operated, synthetic-only Prime Agent harness pilot. No repository edits."""
from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import stat
import subprocess
import sys
import time


@dataclass(frozen=True)
class Task:
    id: str
    output: str
    dependencies: tuple[str, ...]
    contract: str
    gate: str


# Original synthetic workload: deterministic data processing, not Eador data/rules.
TASKS = (
    Task('normalize', 'normalize.py', (), '''Implement normalize(rows).
Rows are (name, integer_count) pairs. Trim surrounding whitespace, lowercase
names, reject blank names or negative counts with ValueError, sum duplicates.
Return a new list of (name, total) pairs sorted by name. Do not mutate input.
Empty input returns []. Zero counts are retained. Names are strings; counts
are integers. Only Python standard library is allowed.''', '''
from normalize import normalize
rows = [(' B ', 3), ('a', 0), ('b', 2)]
assert normalize(rows) == [('a', 0), ('b', 5)]
assert rows == [(' B ', 3), ('a', 0), ('b', 2)]
assert normalize([]) == []
assert normalize([(' X ', 0)]) == [('x', 0)]
for bad in [[(' ', 4)], [('x', -1)]]:
    try: normalize(bad)
    except ValueError: pass
    else: raise AssertionError('missing validation')
'''),
    Task('allocate', 'allocate.py', (), '''Implement allocate(counts, limit).
counts is a list of nonnegative integers; limit is a nonnegative integer.
Return a new list with at most limit total units, exhausting earlier positions
before later positions. Preserve length and never mutate counts. Raise
ValueError for a negative limit or any negative count, even after the limit is
exhausted. Only Python standard library is allowed.''', '''
from allocate import allocate
assert allocate([4, 3, 5], 6) == [4, 2, 0]
assert allocate([0, 3, 0], 10) == [0, 3, 0]
assert allocate([], 0) == []
assert allocate([3, 5], 0) == [0, 0]
a = [2, 3]; assert allocate(a, 2) == [2, 0] and a == [2, 3]
for counts, limit in [([1], -1), ([0, -1], 0)]:
    try: allocate(counts, limit)
    except ValueError: pass
    else: raise AssertionError('missing validation')
'''),
    Task('report', 'report.py', ('normalize', 'allocate'), '''Implement
report(rows, limit). Import and call normalize.normalize and allocate.allocate;
do not duplicate their algorithms. Normalize the rows, allocate the normalized
counts in name order, return a list of (name, allocated_count) pairs including
zero rows. Propagate ValueError. Do not modify the dependency files. Only
Python standard library is allowed.''', '''
import report as module
assert module.report([('B', 7), (' a ', 2), ('b', 3)], 5) == [('a', 2), ('b', 3)]
assert module.report([('c', 2), ('a', 1)], 0) == [('a', 0), ('c', 0)]
assert module.report([], 3) == []
for rows, limit in [([(' ', 2)], 3), ([('a', 1)], -1)]:
    try: module.report(rows, limit)
    except ValueError: pass
    else: raise AssertionError('missing validation')
'''),
)
BY_ID = {t.id: t for t in TASKS}
MODES = ('codex', 'flash', 'external', 'native')
CREDENTIAL = 'DEEPSEEK_API_KEY'
ROOT = Path(__file__).resolve().parents[1]


def atomic_json(path, value):
    temp = path.with_suffix('.tmp')
    temp.write_text(json.dumps(value, indent=2, sort_keys=True) + '\n')
    temp.replace(path)


def plan():
    return [{'id': t.id, 'output': t.output, 'dependencies': list(t.dependencies),
             'contract': t.contract,
             'gate_sha256': hashlib.sha256(t.gate.encode()).hexdigest()} for t in TASKS]


def prompt(tasks, native=False):
    instructions = ['You are executing an original synthetic harness experiment, not an EGO task.',
                    'Use only files in this working directory. Do not inspect credentials, '
                    'project files, other sessions, or outside paths. No VCS, network tools, '
                    'configuration changes, or extra files. Only edit the listed output files.',
                    'For your own Python checks, use python -B to avoid creating bytecode caches. '
                    'Do not change the specification. Return a concise handoff; tests are run by the owner.']
    if native:
        instructions += ['You are the orchestrator only. Spawn exactly one native RLM child '
                         'for each task with model="deepseek/deepseek-v4-flash" and thinking="high". '
                         'Assign disjoint output paths; run normalize and allocate independently, '
                         'collect both before assigning report. Do not implement any output yourself. '
                         'Do not retry or fall back. If a dependency fails, stop its dependent. '
                         'Collect all children and report their identifiers and resolved models.']
    else:
        instructions += ['Implement assigned tasks directly in dependency order. Do not delegate.']
    for t in tasks:
        instructions += [f'Task {t.id}; output {t.output}; dependencies {t.dependencies or "none"}:\n{t.contract}']
    return '\n\n'.join(instructions)


def environment(key=None):
    # Deliberately pass a small host environment; HOME still contains Prime credentials.
    allowed = {'PATH', 'HOME', 'USER', 'LOGNAME', 'SHELL', 'LANG', 'TERM', 'VIRTUAL_ENV',
               'HTTP_PROXY', 'HTTPS_PROXY', 'ALL_PROXY', 'NO_PROXY', 'http_proxy',
               'https_proxy', 'all_proxy', 'no_proxy', 'SSL_CERT_FILE', 'SSL_CERT_DIR'}
    env = {k: v for k, v in os.environ.items() if k in allowed or k.startswith(('LC_', 'XDG_'))}
    env['PYTHONDONTWRITEBYTECODE'] = '1'
    if key is not None:
        env[CREDENTIAL] = key
    return env


def read_key(path):
    if path.is_symlink() or not path.is_file() or stat.S_IMODE(path.stat().st_mode) & 0o077:
        raise ValueError('credential file must be a regular private file (chmod 600)')
    values = [line.split('=', 1)[1].strip() for line in path.read_text().splitlines()
              if line.startswith(CREDENTIAL + '=')]
    if len(values) != 1 or not values[0]:
        raise ValueError('expected one nonempty DEEPSEEK_API_KEY entry')
    return values[0]


def bytecode_cache(work, allowed_sources):
    """Recognize only bounded CPython cache artifacts of declared source files.

    Never trust or execute cache contents; the caller must exclude them from gates.
    """
    cache = work / '__pycache__'
    if not os.path.lexists(cache):
        return []
    if cache.is_symlink() or not cache.is_dir():
        raise ValueError('unexpected bytecode cache type')
    stems = {Path(name).stem for name in allowed_sources if name.endswith('.py')}
    entries = sorted(cache.iterdir())
    if len(entries) > 32:
        raise ValueError('too many bytecode cache entries')
    for p in entries:
        match = re.fullmatch(r'(.+)\.cpython-[0-9]{2,4}(?:\.opt-[12])?\.pyc', p.name)
        if (not match or match[1] not in stems or p.is_symlink() or not p.is_file()
                or p.stat().st_nlink != 1 or p.stat().st_size > 256 * 1024):
            raise ValueError(f'unexpected bytecode cache entry: {p.name}')
    return [p.name for p in entries]


def snapshot(work, *, bytecode_for=None):
    if work.is_symlink() or not work.is_dir():
        raise ValueError("workspace is not a regular directory")
    result = {}
    if bytecode_for is not None:
        bytecode_cache(work, bytecode_for)
    for p in work.iterdir():
        if bytecode_for is not None and p.name == '__pycache__':
            continue
        if p.is_symlink() or not p.is_file() or p.stat().st_nlink != 1:
            raise ValueError(f'non-regular output or unexpected directory: {p.name}')
        if p.stat().st_size > 64 * 1024:
            raise ValueError(f'oversized synthetic file: {p.name}')
        result[p.name] = hashlib.sha256(p.read_bytes()).hexdigest()
    return result


def validate(work, before, outputs, *, allow_bytecode=False):
    allowed = set(before) | set(outputs)
    after = snapshot(work, bytecode_for=allowed if allow_bytecode else None)
    if set(after) != set(before) | set(outputs):
        raise ValueError('unexpected, missing, or removed workspace paths')
    if any(after[name] != digest for name, digest in before.items() if name not in outputs):
        raise ValueError('dependency input modified')
    if any(not (work / name).read_bytes().strip() for name in outputs):
        raise ValueError('empty output file')
    return after


def run_process(command, cwd, env, log, timeout):
    # On timeout terminate the local process group. A daemon-owned child can outlive it.
    with log.open('wb') as stream:
        proc = subprocess.Popen(command, cwd=cwd, env=env, stdout=stream,
                                stderr=subprocess.STDOUT, start_new_session=True)
        try:
            return proc.wait(timeout=timeout)
        except BaseException:
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            proc.wait()
            raise


def gate(work, tasks, log_dir, timeout=30):
    # Do not import model-generated source into the scheduler process. These tests are
    # owner-authored, but the child Python is still untrusted code, NOT a sandbox.
    for t in tasks:
        code = 'import sys; sys.path.insert(0, sys.argv[1])\n' + t.gate
        env = {'PATH': os.environ.get('PATH', '/usr/bin:/bin'), 'LANG': 'C.UTF-8'}
        rc = run_process([sys.executable, '-I', '-B', '-c', code, str(work)], work,
                         env, log_dir / f'gate-{t.id}.log', timeout)
        if rc:
            raise ValueError(f'owner gate failed: {t.id}')


def usage(sessions, native=False):
    paths = sorted(sessions.rglob('*.jsonl'))
    roots = list(paths)
    if native:
        for p in roots:
            if re.fullmatch(r'[0-9a-fA-F-]{36}', p.stem):
                child_root = Path.home() / '.prime/agent/session-artifacts' / p.stem
                if child_root.is_dir():
                    paths.extend(child_root.rglob('*.jsonl'))
    records = []
    warnings = []
    for p in sorted(set(x.resolve() for x in paths)):
        totals = {}
        try:
            for line in p.read_text().splitlines():
                rec = json.loads(line)
                msg = rec.get('message', {})
                if msg.get('role') != 'assistant' or not isinstance(msg.get('usage'), dict):
                    continue
                u = msg['usage']
                model = f"{msg.get('provider', '?')}/{msg.get('model', '?')}"
                row = totals.setdefault(model, {'responses': 0, 'input': 0, 'output': 0,
                                               'cacheRead': 0, 'cacheWrite': 0, 'reported_cost_usd': 0.0,
                                               'missing_cost_responses': 0})
                row['responses'] += 1
                for field in ('input', 'output', 'cacheRead', 'cacheWrite'):
                    row[field] += u.get(field, 0) or 0
                cost = u.get('cost', {}).get('total')
                if isinstance(cost, (int, float)):
                    row['reported_cost_usd'] += cost
                else:
                    row['missing_cost_responses'] += 1
            for model, totals_row in totals.items():
                records.append({'session_file': str(p), 'model': model, **totals_row})
        except (OSError, ValueError, TypeError, AttributeError) as exc:
            warnings.append(f'cannot parse {p.name}: {type(exc).__name__}')
    if not records:
        warnings.append('no usage records; missing telemetry is not zero usage')
    if native:
        flash_sessions = {row['session_file'] for row in records
                          if row['model'] in ('deepseek/deepseek-v4-flash', 'deepseek/deepseek-flash')}
        if len(flash_sessions) != len(TASKS):
            warnings.append('expected three independently observable Flash child session files; inspect native artifacts')
    return {'records': records, 'warnings': warnings}


def invoke(work, directory, tasks, mode, key, executable, timeout):
    sessions = directory / 'sessions'
    sessions.mkdir()
    is_codex = mode in ('codex', 'native')
    provider, model, thinking = ('openai-codex', 'gpt-6.3-astra', 'low') if is_codex else (
        'deepseek', 'deepseek-v4-flash', 'high')
    command = [executable, '--cwd', str(work), '--provider', provider, '--model', model,
               '--thinking', thinking, '--no-context-files', '--session-dir', str(sessions),
               '--print', prompt(tasks, native=mode == 'native')]
    start = time.monotonic()
    try:
        rc = run_process(command, work, environment(key if mode != 'codex' else None),
                         directory / 'agent.log', timeout)
        if rc:
            raise ValueError(f'agent exit {rc}')
    finally:
        atomic_json(directory / 'usage.json', usage(sessions, native=mode == 'native'))
        atomic_json(directory / 'execution.json', {'provider': provider, 'model': model,
                    'thinking': thinking, 'elapsed_seconds': time.monotonic() - start})


def capsule(directory, tasks, dependencies, mode, key, executable, timeout):
    directory.mkdir()
    work = directory / 'work'
    work.mkdir()
    for name, src in dependencies.items():
        shutil.copyfile(src, work / name)
    before = snapshot(work)
    outputs = [t.output for t in tasks]
    started = time.monotonic()
    result = {'state': 'FAILED', 'task_ids': [t.id for t in tasks]}
    try:
        invoke(work, directory, tasks, mode, key, executable, timeout)
        after = validate(work, before, outputs, allow_bytecode=True)
        cache = work / '__pycache__'
        if os.path.lexists(cache):
            archived = directory / 'python-bytecode-cache'
            result['archived_bytecode'] = bytecode_cache(work, after)
            if os.path.lexists(archived):
                raise ValueError('bytecode archive destination occupied')
            cache.rename(archived)
        # A Python import may load existing bytecode even with -B. The cache
        # must be removed from the import path before running any owner gate.
        if validate(work, before, outputs) != after:
            raise ValueError('output changed while quarantining bytecode')
        gate(work, tasks, directory)
        if validate(work, before, outputs) != after:
            raise ValueError('gate changed the output files')
        result.update(state='GATE_PASS', hashes={name: after[name] for name in outputs})
    except (OSError, ValueError, subprocess.SubprocessError) as exc:
        result['error'] = str(exc)
    result['elapsed_seconds'] = time.monotonic() - started
    atomic_json(directory / 'result.json', result)
    return result


def execute(run_dir, mode, key, executable, timeout, workers):
    run_dir.mkdir(parents=True, exist_ok=False, mode=0o700)
    started = time.monotonic()
    atomic_json(run_dir / 'plan.json', {'mode': mode, 'tasks': plan(), 'workers': workers,
                'timeout_seconds_per_invocation': timeout, 'pilot_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest()})
    results = {}
    if mode == 'external':
        pending = set(BY_ID)
        with ThreadPoolExecutor(max_workers=workers) as pool:
            while pending:
                blocked = {name for name in pending if any(d in results and results[d]['state'] != 'GATE_PASS'
                            for d in BY_ID[name].dependencies)}
                for name in sorted(blocked):
                    results[name] = {'state': 'BLOCKED', 'error': 'dependency did not pass'}
                pending -= blocked
                ready = sorted(name for name in pending if all(d in results and results[d]['state'] == 'GATE_PASS'
                               for d in BY_ID[name].dependencies))
                if not ready:
                    if pending:
                        raise ValueError('dependency graph not schedulable')
                    break
                futures = {}
                for name in ready:
                    task = BY_ID[name]
                    deps = {BY_ID[d].output: run_dir / d / 'work' / BY_ID[d].output for d in task.dependencies}
                    futures[name] = pool.submit(capsule, run_dir / name, (task,), deps,
                                                'flash', key, executable, timeout)
                for name in ready:
                    results[name] = futures[name].result()
                    atomic_json(run_dir / 'ledger.json', results)
                pending -= set(ready)
    else:
        results['whole'] = capsule(run_dir / 'whole', TASKS, {}, mode, key, executable, timeout)
    atomic_json(run_dir / 'ledger.json', results)
    state = 'FAILED'
    if all(r['state'] == 'GATE_PASS' for r in results.values()):
        aggregate = run_dir / 'candidate'
        aggregate.mkdir()
        try:
            for task in TASKS:
                owner = task.id if mode == 'external' else 'whole'
                source = run_dir / owner / 'work'
                if snapshot(source).get(task.output) != results[owner]['hashes'][task.output]:
                    raise ValueError(f'output changed after local validation: {task.output}')
                shutil.copyfile(source / task.output, aggregate / task.output)
            before = snapshot(aggregate)
            gate(aggregate, TASKS, run_dir)
            if snapshot(aggregate) != before:
                raise ValueError('aggregate gate modified output')
            state = 'REVIEW_READY'
        except (OSError, ValueError, subprocess.SubprocessError) as exc:
            results['aggregate'] = {'state': 'FAILED', 'error': str(exc)}
    summary = {'mode': mode, 'state': state, 'elapsed_seconds': time.monotonic() - started,
               'results': results, 'semantic_acceptance': False,
               'usage': [json.loads(p.read_text()) for p in sorted(run_dir.glob('*/usage.json'))]}
    atomic_json(run_dir / 'summary.json', summary)
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--mode', choices=MODES, default='external')
    parser.add_argument('--execute', action='store_true', help='explicitly authorize billable model calls')
    parser.add_argument('--run-dir', type=Path, help='new directory under .local/harness-pilot')
    parser.add_argument('--workers', type=int, choices=(1, 2), default=2)
    parser.add_argument('--timeout', type=int, default=300)
    args = parser.parse_args()
    if not args.execute:
        print(json.dumps({'mode': args.mode, 'tasks': plan(), 'billable_calls': False}, indent=2))
        return 0
    try:
        if args.timeout < 1 or not args.run_dir:
            raise ValueError('positive timeout and explicit --run-dir required')
        allowed = ROOT / '.local/harness-pilot'
        target = args.run_dir.absolute()
        if allowed.resolve() != allowed or target.resolve() != target or target.parent != allowed:
            raise ValueError('run-dir must be a new direct child of .local/harness-pilot, without symlinks')
        executable = shutil.which('prime-agent-proxy')
        if executable is None:
            raise ValueError('prime-agent-proxy not found')
        if args.mode != 'codex':
            if subprocess.run(['git', 'check-ignore', '-q', '--', '.env'], cwd=ROOT).returncode:
                raise ValueError('.env must be untracked and ignored before loading credentials')
            key = read_key(ROOT / '.env')
        else:
            key = None
        os.umask(0o077)
        summary = execute(target, args.mode, key, executable, args.timeout, args.workers)
        print(json.dumps(summary, indent=2))
        return 0 if summary['state'] == 'REVIEW_READY' else 1
    except (OSError, ValueError) as exc:
        parser.exit(1, f'pilot failed: {exc}\n')


if __name__ == '__main__':
    sys.exit(main())
