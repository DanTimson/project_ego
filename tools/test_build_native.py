"""Installation boundary: reject wrong source, target or symlink before copying."""
from pathlib import Path

import pytest

from tools.build_native import build, validate


def test_wrong_source(tmp_path: Path):
    with pytest.raises(ValueError):
        build(tmp_path, "all")


@pytest.mark.parametrize("platform", ["windows", "linux"])
def test_bad_or_linked_artifact(tmp_path: Path, platform):
    binary = tmp_path / "extension"
    binary.write_bytes(b"MZ\x00")
    link = tmp_path / "link"
    link.symlink_to(binary)
    with pytest.raises(ValueError, match="regular"):
        validate(link, platform)
    with pytest.raises(ValueError, match="wrong native"):
        validate(binary, platform)
