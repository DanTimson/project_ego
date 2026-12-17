"""Offline tests: no model calls or credentials needed."""
import json
from pathlib import Path
import subprocess
import sys

import tempfile
import unittest
from unittest.mock import patch
from tools import harness_pilot as pilot


SOURCES = {
    'normalize.py': '''def normalize(rows):
    totals = {}
    for name, count in rows:
        name = name.strip().lower()
        if not name or count < 0: raise ValueError()
        totals[name] = totals.get(name, 0) + count
    return sorted(totals.items())
''',
    'allocate.py': '''def allocate(counts, limit):
    if limit < 0 or any(c < 0 for c in counts): raise ValueError()
    result = []
    for c in counts:
        result.append(min(c, limit))
        limit -= result[-1]
    return result
''',
    'report.py': '''from normalize import normalize
from allocate import allocate
def report(rows, limit):
    pairs = normalize(rows)
    return list(zip([n for n, c in pairs], allocate([c for n, c in pairs], limit)))
''',
}


def fake_invoke(work, directory, tasks, mode, key, executable, timeout):
    for task in tasks:
        if task.id == 'report':
            assert (work / 'normalize.py').is_file()
            assert (work / 'allocate.py').is_file()
        (work / task.output).write_text(SOURCES[task.output])
    pilot.atomic_json(directory / 'usage.json', {'records': [], 'warnings': ['test double']})


class HarnessTests(unittest.TestCase):
    def setUp(self):
        ctx = tempfile.TemporaryDirectory()
        self.addCleanup(ctx.cleanup)
        self.tmp = Path(ctx.name)

    def test_modes(self):
        with patch.object(pilot, 'invoke', fake_invoke):
            for mode in pilot.MODES:
                with self.subTest(mode=mode):
                    run = self.tmp / mode
                    result = pilot.execute(run, mode, None, 'unused', 5, 2)
                    self.assertEqual(result['state'], 'REVIEW_READY')
                    self.assertFalse(result['semantic_acceptance'])
                    self.assertEqual(set(pilot.snapshot(run / 'candidate')), set(SOURCES))
                    self.assertTrue((run / 'plan.json').is_file())
                    with self.assertRaises(FileExistsError):
                        pilot.execute(run, mode, None, 'unused', 5, 2)

    def test_failed_dependency(self):
        def fail(work, directory, tasks, *args):
            if tasks[0].id == 'normalize':
                (work / 'normalize.py').write_text('def normalize(rows): return []\n')
            else:
                fake_invoke(work, directory, tasks, *args)
        with patch.object(pilot, 'invoke', fail):
            run = self.tmp / 'run'
            result = pilot.execute(run, 'external', None, 'unused', 5, 2)
            self.assertEqual(result['state'], 'FAILED')
            self.assertEqual(result['results']['normalize']['state'], 'FAILED')
            self.assertEqual(result['results']['allocate']['state'], 'GATE_PASS')
            self.assertEqual(result['results']['report']['state'], 'BLOCKED')
            self.assertFalse((run / 'report').exists())
            self.assertFalse((run / 'candidate').exists())

    def test_scope_and_dependency_integrity(self):
        (self.tmp / 'input.py').write_text('base')
        before = pilot.snapshot(self.tmp)
        (self.tmp / 'result.py').write_text('new')
        pilot.validate(self.tmp, before, ['result.py'])
        (self.tmp / 'extra').write_text('bad')
        with self.assertRaisesRegex(ValueError, 'paths'):
            pilot.validate(self.tmp, before, ['result.py'])
        (self.tmp / 'extra').unlink()
        (self.tmp / 'input.py').write_text('changed')
        with self.assertRaisesRegex(ValueError, 'modified'):
            pilot.validate(self.tmp, before, ['result.py'])
        (self.tmp / 'result.py').unlink()
        (self.tmp / 'result.py').symlink_to(self.tmp / 'input.py')
        with self.assertRaisesRegex(ValueError, 'non-regular'):
            pilot.validate(self.tmp, before, ['result.py'])

    def test_quarantine_bytecode_before_gates(self):
        def cached(work, directory, tasks, *args):
            fake_invoke(work, directory, tasks, *args)
            # Intentionally bogus bytecode: it must never be imported or copied.
            cache = work / '__pycache__'
            cache.mkdir()
            for task in tasks:
                (cache / (Path(task.output).stem + '.cpython-312.pyc')).write_bytes(b'bad cache')
        with patch.object(pilot, 'invoke', cached):
            run = self.tmp / 'run'
            result = pilot.execute(run, 'external', None, 'unused', 5, 2)
            self.assertEqual(result['state'], 'REVIEW_READY')
            for task in pilot.TASKS:
                self.assertEqual(result['results'][task.id]['archived_bytecode'],
                                 [Path(task.output).stem + '.cpython-312.pyc'])
                self.assertTrue((run / task.id / 'python-bytecode-cache').is_dir())
                self.assertFalse((run / task.id / 'work' / '__pycache__').exists())
            self.assertEqual(set(pilot.snapshot(run / 'candidate')), set(SOURCES))

    def test_only_declared_cache_paths_allowed(self):
        (self.tmp / 'allocate.py').write_text(SOURCES['allocate.py'])
        cache = self.tmp / '__pycache__'
        cache.mkdir()
        good = cache / 'allocate.cpython-312.opt-1.pyc'
        good.write_bytes(b'ignored cache')
        self.assertEqual(set(pilot.validate(self.tmp, {}, ['allocate.py'], allow_bytecode=True)),
                         {'allocate.py'})
        with self.assertRaises(ValueError):
            pilot.snapshot(self.tmp)  # strict by default, including in gates
        extra = cache / 'unrelated.cpython-312.pyc'
        extra.write_bytes(b'other')
        with self.assertRaisesRegex(ValueError, 'unexpected bytecode cache entry'):
            pilot.validate(self.tmp, {}, ['allocate.py'], allow_bytecode=True)
        extra.unlink()
        good.unlink()
        good.symlink_to(self.tmp / 'allocate.py')
        with self.assertRaisesRegex(ValueError, 'unexpected bytecode cache entry'):
            pilot.validate(self.tmp, {}, ['allocate.py'], allow_bytecode=True)

    def test_key_and_environment(self):
        p = self.tmp / '.env'
        p.write_text('DEEPSEEK_API_KEY=synthetic-secret\n')
        p.chmod(0o644)
        with self.assertRaisesRegex(ValueError, 'private'):
            pilot.read_key(p)
        p.chmod(0o600)
        self.assertEqual(pilot.read_key(p), 'synthetic-secret')
        with patch.dict('os.environ', {'DEEPSEEK_API_KEY': 'secret', 'OTHER_API_KEY': 'another'}):
            self.assertNotIn('DEEPSEEK_API_KEY', pilot.environment())
            self.assertNotIn('OTHER_API_KEY', pilot.environment('injected'))
            self.assertEqual(pilot.environment('injected')['DEEPSEEK_API_KEY'], 'injected')
            self.assertEqual(pilot.environment()['PYTHONDONTWRITEBYTECODE'], '1')

    def test_session_usage_ignores_blank_terminal_and_keeps_cost(self):
        session = self.tmp / 'sample.jsonl'
        messages = [dict(role='assistant', provider='openai-codex', model='gpt-6.3-astra',
                         usage=dict(input=100, output=5, cacheRead=3, cost=dict(total=.01))),
                    dict(role='assistant', provider='openai-codex', model='gpt-6.3-astra',
                         usage=dict(input=50, output=1, cost=dict(total=.02)), content=[])]
        session.write_text('\n'.join(json.dumps({'message': msg}) for msg in messages))
        result = pilot.usage(self.tmp)
        self.assertFalse(result['warnings'])
        row = result['records'][0]
        self.assertEqual((row['responses'], row['input'], row['output'], row['cacheRead']), (2, 150, 6, 3))
        self.assertAlmostEqual(row['reported_cost_usd'], .03)
        self.assertTrue(pilot.usage(self.tmp, native=True)['warnings'])

    def test_subprocess_adapter_blank_stdout(self):
        fake = self.tmp / 'fake-prime'
        fake.write_text('#!' + sys.executable + '\n' + """import json, os, sys
from pathlib import Path
args = sys.argv[1:]
assert args[args.index('--provider') + 1] == 'deepseek'
assert args[args.index('--model') + 1] == 'deepseek-v4-flash'
assert args[args.index('--thinking') + 1] == 'high'
assert os.environ['DEEPSEEK_API_KEY'] == 'test-key'
assert '--no-context-files' in args
path = Path(args[args.index('--cwd') + 1])
assert path == Path.cwd()
""" + 'sources = ' + repr(SOURCES) + """
for name, text in sources.items():
    if f'output {name};' in args[-1]:
        (path / name).write_text(text)
session = Path(args[args.index('--session-dir') + 1]) / 'fake.jsonl'
session.write_text(json.dumps({'message': {'role': 'assistant', 'provider': 'deepseek',
    'model': 'deepseek-v4-flash', 'usage': {'input': 10, 'output': 5,
    'cost': {'total': .00001}}, 'content': []}}))
""")
        fake.chmod(0o700)
        result = pilot.execute(self.tmp / 'run', 'external', 'test-key', str(fake), 10, 2)
        self.assertEqual(result['state'], 'REVIEW_READY')
        self.assertEqual(len(result['usage']), 3)
        self.assertEqual(sum(r['input'] for u in result['usage'] for r in u['records']), 30)
        self.assertTrue(all(not u['warnings'] for u in result['usage']))

    def test_plan_safe_without_agent(self):
        script = Path(pilot.__file__)
        proc = subprocess.run([sys.executable, str(script), '--mode', 'native'], cwd=self.tmp,
                              check=True, capture_output=True, text=True)
        self.assertFalse(json.loads(proc.stdout)['billable_calls'])
        self.assertFalse(list(self.tmp.iterdir()))


if __name__ == '__main__':
    unittest.main()
