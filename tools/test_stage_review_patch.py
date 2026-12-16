"""Exercise acceptance staging using disposable real Git repositories."""
import subprocess
from pathlib import Path

import pytest

from tools.stage_review_patch import stage


def git(*args):
    return subprocess.check_output(["git", *args])


@pytest.fixture
def repo(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    monkeypatch.delenv("GIT_INDEX_FILE", raising=False)
    git("init", "-q", "-b", "main")
    git("config", "user.name", "Test")
    git("config", "user.email", "test@example.invalid")
    Path(".gitignore").write_text("var\n*.patch\n")
    Path("tools/var").mkdir(parents=True)
    Path("tools/var/source.py").write_text("old\n")
    Path("remove.txt").write_text("remove\n")
    Path("unrelated.txt").write_text("unchanged\n")
    git("add", "-f", ".")
    git("commit", "-qm", "base")
    base = git("rev-parse", "HEAD").decode().strip()
    Path("tools/var/source.py").write_text("new\n")
    Path("tools/var/added.py").write_text("new file\n")
    Path("remove.txt").unlink()
    git("add", "-A", "-f", "--", "tools/var/source.py", "tools/var/added.py", "remove.txt")
    patch = tmp_path / "accepted.patch"
    patch.write_bytes(git("diff", "--cached", "--binary", "--full-index"))
    expected = git("write-tree")
    git("reset", "-q", "HEAD")
    return base, patch, expected


def test_exact_tree_with_ignored_addition_and_deletion(repo):
    base, patch, expected = repo
    assert "staged exact" in stage(patch, base)
    assert git("write-tree") == expected
    git("commit", "-qm", "accepted")
    assert "already equals" in stage(patch, base)


def test_reject_unrelated_staging(repo):
    base, patch, _ = repo
    Path("unrelated.txt").write_text("other work\n")
    git("add", "unrelated.txt")
    before = git("write-tree")
    with pytest.raises(ValueError, match="unrelated staged"):
        stage(patch, base)
    assert git("write-tree") == before


def test_reject_wrong_worktree(repo):
    base, patch, _ = repo
    Path("tools/var/added.py").write_text("wrong\n")
    with pytest.raises(ValueError, match="working tree differs"):
        stage(patch, base)


def test_reject_alternate_staged_version(repo):
    base, patch, _ = repo
    p = Path("tools/var/source.py")
    p.write_text("alternate\n")
    git("add", "-f", str(p))
    p.write_text("new\n")
    before = git("write-tree")
    with pytest.raises(ValueError, match="different staged version"):
        stage(patch, base)
    assert git("write-tree") == before


def test_reject_restored_deletion(repo):
    base, patch, _ = repo
    Path("remove.txt").write_text("remove\n")
    with pytest.raises(ValueError, match="deletion still exists"):
        stage(patch, base)


def test_repository_var_ignore_boundaries():
    root = Path(__file__).resolve().parents[1]
    for path in ("var/unit.var", "other/var/unit.var", "var.zip",
                 "tools/var/var/unit.var", "tools/var/out/unit.json"):
        result = subprocess.run(["git", "check-ignore", "--no-index", "-q", path], cwd=root)
        assert result.returncode == 0, path
    for path in ("tools/var/new_parser.py", "tests/fixtures/var/new_synthetic.var"):
        result = subprocess.run(["git", "check-ignore", "--no-index", "-q", path], cwd=root)
        assert result.returncode == 1, path
