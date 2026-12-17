"""Private static-document index. See docs/reference/CX036_REFERENCE.md."""

import argparse
import io
import json
import os
import re
import stat
import zipfile
from hashlib import sha256
from html.parser import HTMLParser
from pathlib import Path
from tempfile import NamedTemporaryFile

ROOT = Path(__file__).resolve().parents[1]
PINS = ROOT / 'docs/reference/CX036_SOURCES.json'
BOOKS = ROOT / '.local/cx036/books'
ARCHIVES = {
    'genesis-doc-1.05.1': 'EGO_GENESIS_DOCUMENTATION',
    'nh-doc-26.0620.f01': 'EGO_NH_DOCUMENTATION',
}
STRUCTURE = set('table thead tbody tfoot caption tr td th ul ol li dl dt dd sup sub pre br p b strong div img h1 h2 h3 h4 h5 h6'.split())


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(data):
    return sha256(data).hexdigest()


def encode(obj):
    return json.dumps(obj, sort_keys=True, ensure_ascii=False, separators=(',', ':')).encode()


def checked(path, pin):
    require(path.is_file() and not path.is_symlink() and path.stat().st_size == pin['size'],
            f'missing or bad size/type: {path}')
    data = path.read_bytes()
    require(digest(data) == pin['sha256'], f'stale or corrupt: {path}')
    return data


def members(archive):
    entries = archive.infolist()
    require(len(entries) <= 5000 and sum(i.file_size for i in entries) <= 80_000_000,
            'archive limits exceeded')
    seen = set()
    for i in entries:
        path = i.filename.removesuffix('/')
        require(i.filename == i.orig_filename and not re.search(r'[\\:\x00-\x1f]', path)
                and all(part not in ('', '.', '..') for part in path.split('/'))
                and stat.S_IFMT(i.external_attr >> 16) in (0, stat.S_IFREG, stat.S_IFDIR)
                and not (i.flag_bits & 1) and i.file_size <= 3_000_000
                and path.casefold() not in seen, f'unsafe or duplicate: {path!r}')
        seen.add(path.casefold())
    return sorted(i.filename for i in entries if i.filename.lower().endswith('.html'))


def sources(pins):
    for book, variable in ARCHIVES.items():
        data = checked(Path(os.environ[variable]), pins['documentation'][book])
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            for path in members(archive):
                raw = archive.read(path)
                charset = re.search(rb'charset=([\w-]+)', raw[:400].lower())
                if charset:
                    codec = {b'windows-1251': 'cp1251', b'utf-8': 'utf-8-sig'}[charset[1]]
                else:
                    require((book, path) == ('nh-doc-26.0620.f01', 'eadoropedia/menu.html'),
                            f'no charset: {path}')
                    codec = 'cp1251'
                kind = 'mixed/unknown'
                if path in ('eadoropedia/mechanics.html', 'eadoropedia/tips.html'):
                    kind = 'likely editorial'
                elif '/tables/' in path:
                    kind = 'likely generated'
                yield book, path, raw, codec, kind
    nh = pins['nh_distribution']
    root = Path(os.environ['EGO_NH_DISTRIBUTION']).resolve(strict=True)
    for path, pin in sorted(nh['files'].items()):
        if path.startswith('Text/'):
            target = root / path
            require(target.resolve() == target, f'unsafe Text path: {path}')
            yield nh['id'], path, checked(target, pin), 'cp1251', 'text'


class Events(HTMLParser):
    """Keep source order, not a browser's inferred DOM."""

    def __init__(self):
        super().__init__()
        self.rows = []
        self.hidden = False

    def handle_starttag(self, tag, attrs):
        if tag in ('script', 'style'):
            self.hidden = True
            return
        attrs = dict(attrs)
        for anchor in dict.fromkeys((attrs.get('id'), attrs.get('name') if tag == 'a' else None)):
            if anchor:
                self.rows.append([self.getpos()[0], '#', anchor])
        meta = {k: v for k, v in attrs.items() if k in ('rowspan', 'colspan', 'start', 'alt', 'title')}
        if 'niceheader' in (attrs.get('class') or '').split():
            meta['level'] = 1
        elif re.fullmatch('h[1-6]', tag):
            meta['level'] = int(tag[1])
        if tag in STRUCTURE or meta:
            self.rows.append([self.getpos()[0], tag, meta or None])

    def handle_endtag(self, tag):
        if tag in ('script', 'style'):
            self.hidden = False
        elif tag in STRUCTURE:
            self.rows.append([self.getpos()[0], '/' + tag, None])

    def handle_data(self, data):
        if not self.hidden:
            self.rows.append([self.getpos()[0], 'text', data])


def index(text, kind):
    if kind == 'text':
        return [[n, 'line', value] for n, value in enumerate(text.splitlines(), 1)]
    parser = Events()
    parser.feed(text)
    parser.close()
    return parser.rows


def save(path, data):
    with NamedTemporaryFile(dir=path.parent, delete=False) as f:
        f.write(data)
    Path(f.name).replace(path)


def load(action):
    require(BOOKS.resolve() == BOOKS, 'unsafe output root')
    manifest = BOOKS / 'manifest.json'
    pins = PINS.read_bytes()
    identity = dict(generator=digest(Path(__file__).read_bytes()), pins=digest(pins))
    pages = {}
    if action == 'prep':
        BOOKS.mkdir(mode=0o700, parents=True, exist_ok=True)
    else:
        old = json.loads(manifest.read_bytes())
        require(old['identity'] == identity, 'stale manifest')
    for book, path, raw, codec, kind in sources(json.loads(pins)):
        target = BOOKS / (digest(encode([book, path])) + '.json')
        pin = {}
        if action == 'prep':
            data = encode(index(raw.decode(codec), kind))
            save(target, data)
            pin = dict(size=len(data), sha256=digest(data))
        else:
            entry = old['pages'][book][path]
            pin = dict(size=entry['size'], sha256=entry['sha256'])
            checked(target, pin)
        pages.setdefault(book, {})[path] = dict(pin, source=digest(raw), codec=codec,
                                               kind=kind, file=target.name)
    data = encode(dict(identity=identity, pages=pages))
    if action == 'prep':
        save(manifest, data)
    else:
        require(data == manifest.read_bytes(), 'stale manifest contents')
    return pages, digest(data)


def matches(rows, anchor, search):
    start, stop = 0, len(rows)
    if anchor is not None:
        hits = [i for i, row in enumerate(rows) if row[1:] == ['#', anchor]]
        require(len(hits) == 1, f'missing or ambiguous anchor: {anchor}')
        start = hits[0]
        stop = next((i for i in range(start + 1, stop) if rows[i][1] == '#'), stop)
    hierarchy = []
    for i in range(stop):
        line, tag, value = rows[i]
        if isinstance(value, dict) and 'level' in value:
            hierarchy = [h for h in hierarchy if h[0] < value['level']]
            hierarchy.append([value['level'], i])
        if i < start:
            continue
        if search and (tag not in ('text', 'line') or search.casefold() not in value.casefold()):
            continue
        yield [i, line, hierarchy, tag, value]


def query(pages, book, path=None, anchor=None, search='', offset=0, limit=30):
    require(type(limit) is int and 1 <= limit <= 100 and type(offset) is int
            and 0 <= offset <= 10_000_000, 'invalid bounds')
    require(isinstance(search, str) and len(search) <= 128, 'invalid search')
    require(path is not None or anchor is None, 'anchor needs exact path')
    results = []
    for name in ([path] if path is not None else sorted(pages[book])):
        entry = pages[book][name]
        rows = json.loads(checked(BOOKS / entry['file'], entry))
        for row in matches(rows, anchor, search):
            if offset:
                offset -= 1
                continue
            results.append([book, name, *row])
            if len(results) >= limit:
                return results
    require(results, 'no results')
    return results


def main():
    cli = argparse.ArgumentParser()
    sub = cli.add_subparsers(dest='action', required=True)
    for command in ('prep', 'verify'):
        sub.add_parser(command)
    q = sub.add_parser('query')
    q.add_argument('book')
    q.add_argument('path', nargs='?')
    q.add_argument('--search', default='')
    q.add_argument('--anchor')
    q.add_argument('--limit', type=int, default=30)
    q.add_argument('--offset', type=int, default=0)
    sub.add_parser('batch').add_argument('requests', help='JSON array of query objects')
    args = vars(cli.parse_args())
    action = args.pop('action')
    pages, fingerprint = load(action)
    if action in ('prep', 'verify'):
        print(fingerprint, {k: len(v) for k, v in pages.items()})
        return
    requests = [args]
    if action == 'batch':
        require(len(args['requests']) <= 8192, 'oversize batch')
        requests = json.loads(args['requests'])
        require(isinstance(requests, list) and 1 <= len(requests) <= 8, 'invalid batch')
    result = []
    for request in requests:
        result.append(query(pages, **request))
        require(len(encode(result)) <= 131072, 'reduce result size')
    print(encode(result).decode())


if __name__ == '__main__':
    try:
        main()
    except (OSError, KeyError, TypeError, ValueError, zipfile.BadZipFile) as exc:
        raise SystemExit(f'reference error: {exc}') from exc
