"""Private NH-001 reference index; rebuild and verify before every query."""

import argparse
import hashlib
import json
import os
import re
from pathlib import Path

DOCS = Path(__file__).resolve().parents[1] / 'docs'
REFERENCE = DOCS / 'reference'
SESSION = 'NH-001'
VERSION = 'nh-25.0101'
REPORT_HASH = '2c5d96bce0af7a6694298ecc287341a9a82d3d506b45c771c94e955287a00b27'


def checked(path, digest, size):
    if path.is_symlink() or not path.is_file() or path.stat().st_size != size:
        raise ValueError(f'missing or invalid file: {path.name}')
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f'hash mismatch: {path.name}')
    return data


def build(root):
    spec = json.loads((REFERENCE / 'CX036_SOURCES.json').read_bytes())['observation']
    directory = root / VERSION / 'sessions' / SESSION
    directory.resolve().relative_to(root.resolve())
    pins = spec['files']
    names = [f'{i:03}.webp' for i in range(1, 43)]
    if (spec['id'], spec['version'], spec['count']) != (SESSION, VERSION, 42) or set(
        pins
    ) != set(names + ['index.json', 'notes.md']):
        raise ValueError('unexpected NH-001 manifest')

    def load(name):
        return checked(directory / name, pins[name]['sha256'], pins[name]['size'])

    source = json.loads(load('index.json'))
    notes = load('notes.md').decode()
    rows = source['records']
    if (source['session'], source['snapshot'], source['evidence_class'], len(rows)) != (
        SESSION, VERSION, 'reference_capture', len(names)
    ):
        raise ValueError('session identity mismatch')
    records = []
    for name, row in zip(names, rows):
        identity = f'{SESSION}-{name[:3]}'
        if (row['id'], row['path'], row['bytes'], row['sha256']) != (
            identity, name, pins[name]['size'], pins[name]['sha256']
        ) or notes.count('## ' + identity) != 1:
            raise ValueError(f'inconsistent reference: {identity}')
        load(name)
        records.append(dict(id=identity, path=name, tags=row['tags'], visual_reading=row['visible'],
                            owner_notes=row['owner_notes'], notes_anchor='## ' + identity))
    report = checked(REFERENCE / 'NH-001-OWNER_REPORT.md', REPORT_HASH, 1317)
    return dict(session=SESSION, version=VERSION, attribution=spec['attribution'],
                evidence_class='reference_capture', sources=pins, owner_sha256=REPORT_HASH,
                owner_report=report.decode(), records=records)


def search(index, *, session=None, version=None, id=None, tag=(), request=None, requests=None):
    if session not in (None, index['session']) or version not in (None, index['version']):
        raise ValueError('unsupported session or version')
    citations = None
    if request is not None:
        requests = requests or DOCS / 'observations' / 'requests'
        if not re.fullmatch(r'[\w-]+', request):
            raise ValueError('invalid request ID')
        path = requests / (request + '.md')
        if path.is_symlink() or not path.is_file() or path.stat().st_size > 65536:
            raise ValueError('missing or invalid request')
        citations = set(re.findall(r'\bNH-001-\d{3}\b', path.read_text(encoding='utf8')))
    hits = [r for r in index['records'] if id in (None, r['id']) and set(tag) <= set(r['tags'])
            and (citations is None or r['id'] in citations)]
    if not hits:
        raise ValueError('no matching captures')
    return dict(index, records=hits)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ('id', 'session', 'version', 'request'):
        parser.add_argument('--' + field)
    parser.add_argument('--tag', action='append', default=[])
    args = parser.parse_args()
    try:
        root = os.environ.get('EGO_OBSERVATIONS')
        if not root:
            raise ValueError('EGO_OBSERVATIONS required')
        print(json.dumps(search(build(Path(root)), **vars(args)), sort_keys=True))
    except (ValueError, KeyError, OSError) as exc:
        parser.error(str(exc))


if __name__ == '__main__':
    main()
