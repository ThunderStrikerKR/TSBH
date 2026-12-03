"""Run pip-audit using the committed platform lock in a disposable venv."""
import argparse
import os
import platform
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

def main():
    parser = argparse.ArgumentParser()
    target = parser.add_mutually_exclusive_group(required=True)
    target.add_argument("--requirements", type=Path)
    target.add_argument("--site-packages", type=Path)
    parser.add_argument("--wheel-cache", type=Path, help="Optional download cache; installed wheels still require locked hashes")
    args = parser.parse_args()
    cache_args = ["--no-cache-dir"]
    if args.wheel_cache:
        cache = args.wheel_cache.resolve(strict=True)
        if not cache.is_dir():
            raise SystemExit("Invalid wheel cache")
        cache_args = ["--cache-dir", str(cache)]
    if sys.version_info[:2] != (3, 11) or sys.platform not in ("linux", "win32") or platform.machine().lower() not in ("amd64", "x86_64"):
        raise SystemExit("CPython 3.11 Linux/Windows x64 required")
    lock = ROOT / "security" / "auditor" / (sys.platform + "-requirements.lock")
    if not lock.is_file():
        raise SystemExit("Committed auditor lock missing")
    source = (args.requirements or args.site_packages).resolve(strict=True)
    if args.requirements and not source.is_file() or args.site_packages and not source.is_dir():
        raise SystemExit("Invalid audit target")
    env = {**os.environ, "PIP_CONFIG_FILE": os.devnull}
    with tempfile.TemporaryDirectory(prefix="bando-auditor-") as temporary:
        venv = Path(temporary) / "venv"
        def run(*command):
            subprocess.run([str(x) for x in command], check=True, cwd=temporary, env=env)
        embedded = sys.platform == "win32" and (Path(sys.executable).parent / "python311._pth").is_file()
        if embedded:
            # The packaging interpreter includes the verified venv source for
            # pip-audit imports, but is not a full venv/ensurepip distribution.
            # Build a separate target from the same hash-locked auditor inventory.
            from venv import EnvBuilder
            if not callable(EnvBuilder):
                raise RuntimeError("Verified standard library venv import missing")
            # Do not import anything from the OCR tree being audited.
            site = Path(temporary) / "auditor-site"
            run(sys.executable, "-I", "-B", "-m", "pip", "--isolated",
                "--disable-pip-version-check", "install", "--index-url", "https://pypi.org/simple",
                *cache_args, "--only-binary=:all:", "--require-hashes",
                "--ignore-installed", "--target", site, "-r", lock)
            import shutil
            shutil.copytree(Path(sys.executable).parent, venv)
            python = venv / "python.exe"
            (venv / "python311._pth").write_text(
                "python311.zip\n.\n" + str(site) + "\n", encoding="utf-8")
            run(python, "-I", "-B", "-c", "from venv import EnvBuilder; assert callable(EnvBuilder)")
        else:
            run(sys.executable, "-I", "-m", "venv", venv)
            python = venv / ("Scripts/python.exe" if sys.platform == "win32" else "bin/python")
            run(python, "-I", "-m", "pip", "--isolated", "--disable-pip-version-check",
                "install", "--index-url", "https://pypi.org/simple", *cache_args,
                "--only-binary=:all:", "--require-hashes", "--force-reinstall", "-r", lock)
            # Python 3.11 venv may seed setuptools; it is not a resolved dependency.
            run(python, "-I", "-m", "pip", "--isolated", "uninstall", "-y", "setuptools")
        run(python, "-I", "-m", "pip", "--isolated", "check")
        run(python, "-I", "-m", "pip_audit", "--version")
        run(python, "-I", "-m", "pip_audit", "--strict", "--disable-pip", "--require-hashes", "-r", lock)
        if args.requirements:
            run(python, "-I", "-m", "pip_audit", "--strict", "--disable-pip", "--require-hashes", "-r", source)
        else:
            run(python, "-I", "-m", "pip_audit", "--strict", "--path", source)

if __name__ == "__main__":
    main()
