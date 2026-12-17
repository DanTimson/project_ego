import hashlib

import pytest

from tools.observation_index import checked, search


def test_filters(tmp_path):
    row = dict(id='NH-001-123', tags=['a', 'b'])
    index = dict(session='x', version='y', records=[row, dict(id='other', tags=['a'])])
    (tmp_path / 'R.md').write_text('Checked NH-001-123.')
    for query in [dict(tag=['a', 'b']), dict(id=row['id']), dict(request='R', requests=tmp_path)]:
        assert search(index, session='x', version='y', **query)['records'] == [row]
    for query in [dict(version='z'), dict(tag=['c']), dict(request='../R')]:
        with pytest.raises(ValueError):
            search(index, **query)


def test_corruption(tmp_path):
    path = tmp_path / 'copy'
    path.write_bytes(b'bad')
    with pytest.raises(ValueError, match='hash mismatch'):
        checked(path, hashlib.sha256(b'new').hexdigest(), 3)
