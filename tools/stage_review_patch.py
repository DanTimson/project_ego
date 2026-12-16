#!/usr/bin/env python3
"""Owner-only: stage an exact, independently accepted patch, never commit it."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile


def stage(patch: Path, base: str) -> str:
    env = dict(os.environ, GIT_PAGER="cat", GIT_LITERAL_PATHSPECS="1")
    if "GIT_INDEX_FILE" in env:
        raise ValueError("unset GIT_INDEX_FILE before acceptance")

    def git(*args, index=None):
        child = dict(env)
        if index is not None:
            child["GIT_INDEX_FILE"] = str(index)
        return subprocess.check_output(["git", "--no-pager", *args], env=child)

    def paths(*args, index=None):
        return set(git(*args, "-z", index=index).split(b"\0")) - {b""}

    if git("rev-parse", "--show-prefix").strip():
        raise ValueError("run from repository root")
    if git("branch", "--show-current").strip() != b"main":
        raise ValueError("expected canonical main branch")
    base = git("rev-parse", "--verify", base + "^{commit}").decode().strip()
    head = git("rev-parse", "HEAD").decode().strip()
    with tempfile.TemporaryDirectory() as temp:
        index = Path(temp) / "index"
        git("read-tree", base, index=index)
        git("apply", "--cached", "--check", str(patch), index=index)
        git("apply", "--cached", str(patch), index=index)
        git("diff", "--cached", "--check", base, index=index)
        expected = git("write-tree", index=index).strip()
        changed = paths("diff", "--cached", "--name-only", "--no-renames", base, index=index)
        if not changed:
            raise ValueError("empty accepted patch")
        if head != base:
            if (git("rev-parse", "HEAD^1").decode().strip() != base
                    or git("rev-parse", "HEAD^{tree}").strip() != expected
                    or len(git("rev-list", "--parents", "-n", "1", "HEAD").split()) != 2):
                raise ValueError("HEAD is neither the base nor the exact accepted commit")
            if git("write-tree").strip() != expected:
                raise ValueError("index differs from accepted commit")
        else:
            staged = paths("diff", "--cached", "--name-only", "--no-renames", base)
            if staged - changed:
                raise ValueError("unrelated staged paths; refusing to replace index")
        # Compare working files with the accepted tree, including expected additions.
        mismatched = paths("diff", "--name-only", "--no-ext-diff", index=index)
        if mismatched:
            raise ValueError("working tree differs from accepted patch: "
                             + ", ".join(map(os.fsdecode, sorted(mismatched))))
        deleted = paths("diff", "--cached", "--name-only", "--no-renames", "--diff-filter=D", base, index=index)
        if any(os.path.lexists(os.fsdecode(p)) for p in deleted):
            raise ValueError("accepted deletion still exists in working tree")
        if head != base:
            return "PASS: HEAD already equals the accepted patch"
        # Do not silently overwrite alternate staged versions of reviewed files.
        for path in staged:
            name = os.fsdecode(path)
            actual = git("ls-files", "--stage", "--", name)
            wanted = git("ls-files", "--stage", "--", name, index=index)
            if actual != wanted:
                raise ValueError("different staged version: " + name)
        # The exact tree has already been checked. No working files are modified.
        git("read-tree", expected.decode())
        if git("write-tree").strip() != expected:
            raise ValueError("staged tree differs from accepted patch")
        return f"PASS: staged exact accepted tree ({len(changed)} paths)"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True, help="frozen base commit")
    parser.add_argument("patch", type=Path)
    args = parser.parse_args()
    try:
        print(stage(args.patch.resolve(strict=True), args.base))
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        parser.exit(1, f"Acceptance staging failed: {exc}\n")


if __name__ == "__main__":
    main()
