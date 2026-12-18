"""Differential runner. Run from repository root in the owner gate environment."""
import hashlib
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
LOCAL = ROOT / '.local/cx037'
EXP = ROOT / 'experiments/cx037'
BIN = Path(os.environ['CARGO_TARGET_DIR']) / 'release'
FIXTURE = ROOT / 'tests/fixtures/battlefield_fixture.json'
SEED = 37001


def dump(value):
    return json.dumps(value, separators=(',', ':'), sort_keys=True)


def digest(value):
    return hashlib.sha256(dump(value).encode()).hexdigest()


def axial(cell):
    col, row = cell
    return [col - row // 2, row]


def path(a, b, ignore=False, limit=-1):
    return dict(op='path', start=a, goal=b, ignore_occupants=ignore, max_cost=limit)


def reach(a, budget, ignore=False):
    return dict(op='reachable', start=a, budget=budget, ignore_occupants=ignore)


def generated(w, h, count, seed):
    rng = random.Random(seed)

    def cell():
        return axial([rng.randrange(w), rng.randrange(h)])

    tiles = [[rng.choice([0, 1, 1, 1, 2, 3]), rng.random() < .1] for _ in range(w*h)]
    queries = []
    for i in range(count):
        ignore = rng.choice([False, True])
        if i % 2:
            queries.append(reach(cell(), rng.randrange(1 + w + h), ignore))
        else:
            queries.append(path(cell(), cell(), ignore, rng.choice([-1, -1, 0, w, h])))
    return dict(width=w, height=h, tiles=tiles, queries=queries)


def corpus():
    cases = json.loads(FIXTURE.read_text())
    for case in cases['paths'] + cases['reachable']:
        w, h = case['width'], case['height']
        tiles = [[1, False] for _ in range(w*h)]
        for name, pair in [('walls', [0, False]), ('rough', [2, False]),
                           ('occupied', [1, True])]:
            for col, row in case.get(name, []):
                tiles[row*w+col] = pair
        if 'path' in case:
            q = path(axial(case['from']), axial(case['to']), case['ignore_occupants'])
            expected = [[axial(p) for p in (case['path'] or [])]]
        else:
            q = reach(axial(case['centre']), case['budget'])
            expected = case['count']
        yield dict(width=w, height=h, tiles=tiles, queries=[q]), expected
    a, b, c = [0, 0], [1, 0], [1, 1]
    yield dict(width=2, height=2, tiles=[[1, False]]*3 + [[1, True]],
               queries=[path(a, c), path(a, c, limit=1), reach(a, 2), path(a, a)]), [
        [b, c], [], [[0, 0, 0], [0, 1, 1], [1, 0, 1]], []]
    yield dict(width=2, height=1, tiles=[[0, True], [65535, False]],
               queries=[path(a, b), path(b, a), reach(a, 65535)]), [
        [b], [], [[0, 0, 0], [1, 0, 65535]]]
    for i in range(32):
        yield generated(1+i % 14, 1+i*7 % 17, 32, SEED+i), None
    yield generated(64, 64, 4, SEED), None
    yield generated(9, 9, 128, SEED), None
    yield generated(24, 24, 16, SEED), None


def invalid():
    req = generated(2, 2, 2, SEED)
    yield from ['{', 'null', '[]', '{}', dump(req) * 2]
    for key, value in [('width', 0), ('height', 65), ('algorithm', 'x'), ('tiles', []),
                       ('unknown', 0), ('tiles', [[-1, False]]*4), ('tiles', [[1, 0]]*4),
                       ('tiles', [[65536, True]]*4), ('queries', []),
                       ('queries', req['queries']*2049), ('width', 2.0)]:
        yield dump(dict(req, **{key: value}))
    for patch in [dict(start=[-1, 0]), dict(goal=[2147483647, 2]), dict(op='move'),
                  dict(max_cost=-2), dict(ignore_occupants=1), dict(extra=0)]:
        yield dump(dict(req, queries=[req['queries'][1], dict(req['queries'][0], **patch)]))
    yield dump(dict(req, queries=[reach([0, 0], -1)]))


def godot(project, version, *args):
    command = [os.environ['GODOT_'+version], '--headless', '--path', project, *args]
    proc = subprocess.run(command, capture_output=True, text=True, timeout=300)
    output = proc.stdout + proc.stderr
    with (project / 'run.log').open('a') as log:
        log.write(f'exit={proc.returncode}\n{output}')
    if proc.returncode or 'ERROR:' in output:
        raise RuntimeError(f'{version} failed: see {project}/run.log')


def stage(work, version):
    project = work / version
    if version == '43':
        project.mkdir()
        (project / 'project.godot').write_text('config_version=5\n')
        shutil.copy(ROOT / 'core/model/battlefield.gd', project)
        shutil.copy(EXP / 'heap.gd', project)
        shutil.copy(ROOT / 'tools/cx037_grid.gd', project)
    else:
        shutil.copytree(EXP / 'godot_probe', project)
        shutil.copy(BIN / 'libego_gdext.so', project)
        # Headless runtime needs discovery, not editor import or shutdown.
        cache = project / '.godot'
        cache.mkdir()
        (cache / 'extension_list.cfg').write_text('res://probe.gdextension\n')
    if version == '43':
        godot(project, version, '--editor', '--quit')
    return project


def script(project, version, filename, data):
    src, dest = project / 'input.json', project / 'output.json'
    src.write_text(dump(data))
    dest.unlink(missing_ok=True)
    godot(project, version, '--quit-after', '2', '--script', filename, '--', src, dest)
    return json.loads(dest.read_text())


def main():
    work = Path(tempfile.mkdtemp(dir=LOCAL, prefix='validation-'))
    reqs, checks = zip(*corpus())
    print(work, len(reqs), sum(len(r['queries']) for r in reqs), digest(reqs))
    expected = script(stage(work, '43'), '43', 'cx037_grid.gd', reqs)
    texts, wants = [], []
    for i, (req, check, reply) in enumerate(zip(reqs, checks, expected, strict=True)):
        actual = reply['results']
        if check is not None and check != (len(actual[0]) if isinstance(check, int) else actual):
            raise ValueError(f'fixture/edge {i}')
        for mode in [{}, {'algorithm': 'heap'}, {'algorithm': 'sorted'}]:
            texts.append(dump(dict(req, **mode)))
            wants.append(reply)
    print('PASS 4.3 sorted, heap, replay, fixtures and edges', digest(expected))
    for text in invalid():
        texts.append(text)
        wants.append({'error': 'invalid request'})
    for i, (text, want) in enumerate(zip(texts*2, wants*2, strict=True)):
        p = subprocess.run([BIN / 'ego_query'], input=text, capture_output=True,
                           text=True, timeout=30)
        if p.returncode != int('error' in want) or dump(json.loads(p.stdout)) != dump(want):
            raise ValueError(f'CLI mismatch {i}: {text[:120]}')
    print('PASS CLI', len(texts)*2)
    passed = 0
    mismatch = False
    for version in ('47', '48'):
        try:
            replies = script(stage(work, version), version, 'probe.gd', texts*2)
        except (RuntimeError, subprocess.SubprocessError, OSError) as exc:
            print('FAIL load/run', version, exc)
            continue
        if len(replies) != len(wants)*2:
            mismatch = True
            print('FAIL reply count', version)
            continue
        for i, (raw, want) in enumerate(zip(replies, wants*2, strict=True)):
            if dump(json.loads(raw)) != dump(want):
                print('FAIL semantic mismatch', version, i)
                mismatch = True
                break
        else:
            passed += 1
            print('PASS Cx037Bridge', version, len(replies))
    if not passed or mismatch:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
