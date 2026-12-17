"""Private discovery only, for explicitly reviewed NH distributions (CX-036 B)."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import shutil
import tempfile

from tools import content_dat as dat
from tools import prepare_tactical_assets as tactical
from tools.content_prepare import ROOT, compare, digest, inventory, no_links, require, source

STORE = ROOT / '.local/cx036'
REGISTRY = {
    'nh-26.0620.f01': ('CX036_SOURCES.json', 'NH_DISTRIBUTION',
                      'bdddfae957ded7b9680cc95b53083a4e3c44742050c2ed9ac088edf25f8c5d6b'),
}


def inputs(snapshot):
    require(snapshot in REGISTRY, 'unregistered distribution')
    filename, key, pin = REGISTRY[snapshot]
    path = no_links(ROOT / 'docs/reference' / filename)
    dist = json.loads(path.read_bytes())['nh_distribution']
    require(dist['id'] == snapshot and dat._digest(dist) == pin, 'wrong manifest')
    base = source(key)
    require(digest(source(key + '_ARCHIVE')) == dist['archive_sha256'], 'wrong archive')
    hashes = inventory(base)
    compare(dist['files'], {p: dict(size=(base / p).stat().st_size, sha256=h)
                            for p, h in hashes.items()}, snapshot)
    source('GRABBER_SOURCE')
    names = ('cx036_nh', 'content_dat', 'content_prepare', 'prepare_tactical_assets')
    tools = {n: digest(ROOT / 'tools' / (n + '.py')) for n in names}
    return base, dict(distribution=dist, generators=tools, extractor=dat.provenance())


def extract(base, stage, dist):
    names = dat._names(sorted(p for p in dist['files'] if p.startswith('dat/')))
    exports = [(name, stage / 'exports' / name) for name in sorted(names)]
    archives, objects, hashes = {}, {}, {}
    with tempfile.TemporaryDirectory(dir=stage) as build:
        binary = Path(build) / 'eador_dat'
        command = dat.BUILD.copy()
        command[3] = str(dat._grabber() / command[3])
        dat._run(command, binary.parent)
        compiled = digest(binary)
        for name, export in exports:
            path = names[name]
            try:
                objects[name], hashes[name] = dat._extract(binary, base / path, export)
            except (OSError, ValueError, KeyError) as exc:
                raise ValueError(f'{path}: {exc}') from exc
            archives[name] = dict(path=path, objects=len(objects[name]), **dist['files'][path])

    index = stage / 'index.json'
    runtime = tactical.build_index(exports, index)
    tactical.write_index(runtime, index)
    assets = runtime['assets']
    for asset in assets:
        name = asset['archive']
        path = Path(asset['path']).relative_to('exports', name).as_posix()
        asset.update(dat._describe(asset, stage), fourcc=objects[name][asset['source_id']],
                     sha256=hashes[name][path])
    discovery = dict(snapshot=dist['id'], archives=archives, assets=assets)
    tactical.write_index(discovery, stage / 'assets.json')
    return dict(binary=compiled, archives=len(names), objects=len(assets),
                media=dict(Counter(a['media_type'] for a in assets)))


def scan(text):
    """Lexical discovery; slash indices need not be unique. Keep preamble too."""
    records = [dict(index=None, entries=[])]
    for line, raw in enumerate(text.split('\n'), 1):
        header = re.match(r'^/([0-9]+)\b', raw)
        if header:
            records.append(dict(index=int(header[1]), entries=[]))
        entry = dict(line=line, raw=raw)
        if ':' in raw and not header:
            key, value = raw.split(':', 1)
            entry.update(key=key.strip(), value=value.strip())
        records[-1]['entries'].append(entry)
    return records


def schedules(records, ids):
    unsupported = []
    for rec in records:
        rows = []
        for entry in rec['entries']:
            if 'upgrades' not in entry['raw']:
                continue
            match = re.fullmatch(r'Lvl (\d+) upgrades: \((.*)\)\s*', entry['raw'])
            if not match or int(match[1]) != len(rows) + 1:
                break
            if not re.fullmatch(r'\s*\d+,\s*\d+(?:;\s*\d+,\s*\d+)*', match[2]):
                break
            pairs = [list(map(int, row.split(','))) for row in match[2].split(';')]
            if pairs != [[0, 0]] and any(i not in ids or min(i, w) <= 0 for i, w in pairs):
                break
            rows.append(dict(level=int(match[1]), line=entry['line'], pairs=pairs))
        else:
            if rows:
                rec['upgrades'] = rows
                continue
        rec['upgrades'] = None
        unsupported.append(rec['index'])
    return unsupported


def write(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, sort_keys=True), encoding='utf8')


def tables(base, stage):
    directory = stage / 'var'
    directory.mkdir()
    summary = {}
    paths = sorted((base / 'var').glob('*.var'))
    ids = {r['index'] for r in scan((base / 'var/unit_upg.var').read_text('cp1251'))[1:]}
    for path in paths:
        rows = scan(path.read_text('cp1251'))
        records = rows[1:]
        indices = [r['index'] for r in records]
        ambiguous = sorted(i for i, n in Counter(indices).items() if n > 1)
        repeats = Counter()
        for record in rows:
            keys = Counter(e['key'] for e in record['entries'] if 'key' in e)
            repeats.update(k for k, n in keys.items() if n > 1)
        summary[path.stem] = dict(records=len(records), ambiguous=ambiguous, repeated=dict(repeats))
        if path.stem in ('unit', 'unit_upg'):
            require(records and not ambiguous, f'missing or ambiguous {path.stem}')
        if path.stem == 'unit':
            summary['unit']['unsupported'] = schedules(records, ids)
        write(directory / (path.stem + '.json'), rows)
    write(stage / 'tables.json', summary)
    return dict(tables=len(summary), units=summary['unit']['records'],
                upgrades=summary['unit_upg']['records'], unsupported=summary['unit']['unsupported'])


def verify_copy(root, seal, expected):
    actual = inventory(root)
    require(actual.pop('manifest.json', None) == seal, 'invalid manifest seal')
    manifest = json.loads((root / 'manifest.json').read_bytes())
    require(expected == manifest['inputs'], 'stale sources or generator')
    compare(manifest['outputs'], actual, 'NH outputs')
    return manifest


def run(action, snapshot):
    base, checked = inputs(snapshot)
    root = no_links(STORE / snapshot)
    seal = no_links(STORE / (snapshot + '.sha256'))
    if action == 'prepare':
        STORE.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=STORE, prefix='nh-stage.') as temp:
            stage = Path(temp) / 'product'
            stage.mkdir()
            stats = tables(base, stage)
            stats.update(extract(base, stage, checked['distribution']))
            require(inputs(snapshot) == (base, checked), 'source drift')
            manifest = stage / 'manifest.json'
            write(manifest, dict(inputs=checked, stats=stats, outputs=inventory(stage)))
            if root.exists() or seal.exists():
                require(digest(manifest) == seal.read_text().strip(), 'divergent build')
            else:
                checksum = digest(manifest)
                stage.rename(root)
                with seal.open('x') as stream:
                    print(checksum, file=stream)
    if action == 'check-corruption':
        with tempfile.TemporaryDirectory(dir=STORE, prefix='nh-test.') as temp:
            copy = shutil.copytree(root, Path(temp) / 'copy', symlinks=True)
            verify_copy(copy, seal.read_text().strip(), checked)
            (copy / 'var/unit.json').write_bytes(b'[]')
            try:
                verify_copy(copy, seal.read_text().strip(), checked)
            except ValueError as exc:
                require('var/unit.json' in str(exc), 'unexpected failure')
                print(f'rejected corruption: {exc}')
            else:
                raise ValueError('accepted corruption')
    checksum = seal.read_text().strip()
    manifest = verify_copy(root, checksum, checked)
    outputs = manifest['outputs']
    print(snapshot, manifest['stats'], 'seal', checksum, 'assets', outputs['assets.json'])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['prepare', 'verify', 'check-corruption'])
    parser.add_argument('snapshot', choices=REGISTRY)
    args = parser.parse_args()
    run(args.action, args.snapshot)
