"""One warmup sweep, seven timed sweeps. No concurrent builds or inference."""
import argparse
import json
from pathlib import Path
import platform
import resource
import shutil
import statistics
import subprocess
import tempfile
import time

from cx037_validate import (ROOT, LOCAL, BIN, SEED, generated, dump, digest,
                            stage, godot, script)


def summarize(samples):
    groups = {}
    for rep, mode, n, elapsed in samples:
        if rep:
            groups.setdefault(mode, []).append(elapsed / n)
    result = {}
    for mode, group in groups.items():
        if len(group) != 7:
            raise ValueError(mode)
        result[mode] = [min(group), statistics.median(group), max(group)]
    return dict(raw=samples, us=result)


def measure(work, req, tactical, smoke):
    wire = dump(req)
    singles = [dump(dict(req, queries=[q])) for q in req['queries']]
    result = dict(request=req, sha256=digest(req))
    config = dict(request=req, wire=wire, singles=singles, tactical=tactical, smoke=smoke)
    for version in ('43', '47', '48'):
        data = script(work / version, version, 'cx037_bench.gd', config)
        outcomes = data['outcomes']
        result[version] = summarize(data['samples'])
        if version == '43':
            expected = outcomes.pop('batch')
            result.update(results=digest(expected), tactical=outcomes)
        elif (outcomes['batch'] != expected or outcomes['roundtrip'] != expected or
              outcomes['singles'] != expected['results']):
            raise ValueError(f'bridge {version}')
    actual = subprocess.check_output([BIN / 'ego_query'], input=wire, text=True)
    if json.loads(actual) != expected:
        raise ValueError('CLI mismatch')
    if not smoke:
        output = subprocess.check_output([BIN / 'grid_time'], input=wire, text=True)
        samples = []
        for line in output.splitlines():
            rep, mode, count, us = line.split()
            samples.append([int(rep), mode, int(count), int(us)])
        result['rust'] = summarize(samples)
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--smoke', action='store_true')
    args = parser.parse_args()
    work = Path(tempfile.mkdtemp(dir=LOCAL, prefix='bench-'))
    specs = {k: json.loads((ROOT / f'tests/scenarios/{k}.json').read_text())
             for k in ('skirmish', 'actions')}
    data = dict(platform=platform.platform(), tactical_sha256=digest(specs), seed=SEED,
                units='raw: sweep, mode, batch count, elapsed us; us: min median max')
    print(work, flush=True)
    for version in ('43', '47', '48'):
        project = stage(work, version)
        shutil.copy(ROOT / 'tools/cx037_bench.gd', project)
        if version == '43':
            # Keep one Battlefield class and import unchanged authored scripts only.
            (project / 'battlefield.gd').unlink()
            for source in (ROOT / 'core').rglob('*.gd'):
                dest = project / source.relative_to(ROOT)
                dest.parent.mkdir(exist_ok=True, parents=True)
                shutil.copy(source, dest)
            godot(project, version, '--editor', '--quit')
    cpu = resource.getrusage(resource.RUSAGE_CHILDREN)
    start = time.monotonic()
    for size, n in [(9, 128), (24, 16)]:
        req = generated(size, size, n, SEED)
        data[str(size)] = measure(work, req, specs if size == 9 else {}, args.smoke)
    data['wall_s'] = time.monotonic() - start
    end = resource.getrusage(resource.RUSAGE_CHILDREN)
    data['children_cpu_s'] = end.ru_utime + end.ru_stime - cpu.ru_utime - cpu.ru_stime
    args.output.write_text(json.dumps(data, indent=2) + '\n')
    print('PASS', args.output, data['wall_s'])


if __name__ == '__main__':
    main()
