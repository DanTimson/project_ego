"""Synthetic only: never require local references in the portable suite."""

import io
import zipfile

import pytest

from tools import reference_books as books


def test_static_section_preserves_context():
    rows = books.index(
        '<h1>Root</h1><h2 id="a">Detail</h2><script>hidden</script>'
        '<table><tr><td rowspan="2">x<sup>2</sup></td></tr></table>'
        '<ul><li>alpha</li></ul><a name="b">next</a>', 'mixed/unknown')
    section = list(books.matches(rows, 'a', ''))
    tags = [r[3] for r in section]
    assert tags == ['#', 'h2', 'text', '/h2', 'table', 'tr', 'td', 'text', 'sup',
                    'text', '/sup', '/td', '/tr', '/table', 'ul', 'li', 'text', '/li', '/ul']
    assert section[6][-1] == {'rowspan': '2'}
    assert section[9][-1] == '2'
    assert section[9][2] == [[1, 0], [2, 4]]
    with pytest.raises(ValueError, match='ambiguous'):
        list(books.matches(rows + rows, 'b', ''))


def test_zip_aliases_and_escapes():
    for name in ('../x', '/abs', 'C:x', 'a\\b', 'INDEX.html'):
        with zipfile.ZipFile(io.BytesIO(), 'w') as archive:
            archive.writestr('index.html', '')
            archive.writestr(name, '')
            with pytest.raises(ValueError, match='unsafe'):
                books.members(archive)


def test_line_search_and_corruption(monkeypatch, tmp_path):
    monkeypatch.setattr(books, 'BOOKS', tmp_path)
    data = books.encode(books.index('Alpha\r\n\r\nALPHA', 'text'))
    page = tmp_path / 'fixture'
    page.write_bytes(data)
    index = {'test': {'sample': dict(size=len(data), sha256=books.digest(data), file=page.name)}}
    assert books.query(index, 'test', search='alpha', offset=1) == [
        ['test', 'sample', 2, 3, [], 'line', 'ALPHA']]
    with pytest.raises(ValueError, match='bounds'):
        books.query(index, 'test', limit=101)
    page.write_bytes(data.replace(b'Alpha', b'Omega'))
    with pytest.raises(ValueError, match='corrupt'):
        books.query(index, 'test')
