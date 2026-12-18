"""Build the pinned production extension, including on clean release stages."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

TARGETS = {
    "linux": ("x86_64-unknown-linux-gnu", "libego_gdext.so"),
    "windows": ("x86_64-pc-windows-gnu", "ego_gdext.dll"),
}


def regular(path: Path) -> None:
    if path.resolve() != path or not path.is_file():
        raise ValueError(f"not a regular project file: {path.name}")


def validate(path: Path, platform: str) -> None:
    regular(path)
    with path.open("rb") as f:
        header = f.read(64)
        if platform == "linux":
            good = header.startswith(b"\x7fELF\x02\x01") and header[16:20] == b"\x03\0>\0"
        else:
            f.seek(int.from_bytes(header[60:64], "little"))
            pe = f.read(24)
            good = (header.startswith(b"MZ") and pe.startswith(b"PE\0\0\x64\x86")
                    and len(pe) == 24 and pe[23] & 0x20)
    if not good:
        raise ValueError(f"wrong native artifact: {path.name}")


def build(root: Path, target: str) -> None:
    if root != Path(__file__).resolve().parents[1]:
        raise ValueError("use the absolute project containing this builder")
    workspace = root / "native/rust"
    for name in ("Cargo.toml", "Cargo.lock", "ego_core/Cargo.toml", "ego_gdext/Cargo.toml",
                 "../ego_native.gdextension", "../../project.godot"):
        regular(Path(os.path.abspath(workspace / name)))
    out = root / "native/bin"
    dest = Path(os.environ.get("CARGO_TARGET_DIR", workspace / "target"))
    if out.resolve() != out or dest.resolve() != dest:
        raise ValueError("expected real absolute output directories")
    out.mkdir(exist_ok=True)
    env = dict(os.environ, CARGO_TARGET_DIR=str(dest), CARGO_INCREMENTAL="0",
               CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="x86_64-w64-mingw32-gcc",
               SOURCE_DATE_EPOCH="1")
    # Remap dependency and workspace panic sites; never embed random stage paths.
    for platform in TARGETS if target == "all" else (target,):
        triple, name = TARGETS[platform]
        flags = [f"--remap-path-prefix={base}={alias}" for base, alias in (
            (Path.home(), "/user"), (dest, "/target"), (root, "/project"))]
        if platform == "windows":
            flags.append("-Clink-arg=-Wl,--no-insert-timestamp")
        env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
        subprocess.run(["cargo", "+1.100.1", "build", "--release", "--locked", "--target",
                        triple, "-p", "ego_gdext"], env=env, cwd=workspace, check=True)
        artifact = dest / triple / "release" / name
        validate(artifact, platform)
        final = out / name
        if final.is_symlink() or (final.exists() and not final.is_file()):
            raise ValueError("invalid installation destination")
        with tempfile.TemporaryDirectory(dir=out) as stage:
            staged = Path(stage) / name
            shutil.copy(artifact, staged)
            os.replace(staged, final)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-root", required=True, type=Path)
    parser.add_argument("--target", required=True, choices=[*TARGETS, "all"])
    args = parser.parse_args()
    build(args.source_root, args.target)
