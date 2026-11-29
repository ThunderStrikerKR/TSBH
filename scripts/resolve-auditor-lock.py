"""Generate pip-audit wheel lock candidates without installing any candidate code."""
import json
import platform
import re
import runpy
import sys
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
helpers = runpy.run_path(str(ROOT / "scripts/resolve-ocr-lock.py"))
run, canonical, verify_wheel = (helpers[k] for k in ("run", "canonical", "verify_wheel"))

def main():
    if sys.version_info[:2] != (3, 11) or sys.platform not in ("linux", "win32") or platform.machine().lower() not in ("amd64", "x86_64"):
        raise SystemExit("CPython 3.11 Linux/Windows x64 required")
    output = Path(sys.argv[1]).resolve()
    output.mkdir(parents=True, exist_ok=False)
    wheels = output / "wheels"
    wheels.mkdir()
    report = output / "resolution.json"
    run("install", "--dry-run", "--ignore-installed", "--only-binary=:all:",
        "--no-cache-dir", "--index-url", "https://pypi.org/simple",
        "--report", str(report), "pip-audit==2.10.1")
    selected = {}
    for entry in json.loads(report.read_text(encoding="utf-8"))["install"]:
        name = canonical(entry["metadata"]["name"])
        version = entry["metadata"]["version"]
        info = entry["download_info"]
        url = urlsplit(info["url"])
        digest = info.get("archive_info", {}).get("hashes", {}).get("sha256", "")
        if (entry.get("is_direct") or url.scheme != "https" or url.hostname != "files.pythonhosted.org"
                or url.username or url.password or url.query or url.fragment
                or not url.path.endswith(".whl") or not re.fullmatch(r"[a-f0-9]{64}", digest)
                or not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", name)
                or not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.+-]*", version)
                or name in selected):
            raise ValueError(f"Invalid auditor resolution: {name}")
        selected[name] = (version, digest)
    if selected.get("pip-audit", ("", ""))[0] != "2.10.1":
        raise ValueError("Missing or changed auditor root")
    lock = output / "requirements.lock"
    lock.write_text(f"# Candidate: {sys.platform} x64 CPython 3.11; review required.\n"
                    + "".join(f"{name}=={version} --hash=sha256:{digest}\n"
                              for name, (version, digest) in sorted(selected.items())), encoding="utf-8")
    run("download", "--only-binary=:all:", "--require-hashes", "--no-cache-dir",
        "--index-url", "https://pypi.org/simple", "--dest", str(wheels), "-r", str(lock))
    seen = set()
    for wheel in sorted(wheels.iterdir()):
        if wheel.suffix != ".whl" or not wheel.is_file():
            raise ValueError("Unexpected download")
        name, version, digest = verify_wheel(wheel, selected)
        if name in seen:
            raise ValueError(f"Duplicate wheel: {name}")
        seen.add(name)
    if seen != selected.keys():
        raise ValueError("Incomplete wheelhouse")
    run("install", "--dry-run", "--ignore-installed", "--no-index", "--only-binary=:all:",
        "--find-links", str(wheels), "--require-hashes", "-r", str(lock))
    print(f"Verified {len(seen)} candidate wheels; nothing installed or approved.")
    print("AUDITOR_LOCK_BEGIN")
    print(lock.read_text(encoding="utf-8"), end="")
    print("AUDITOR_LOCK_END")

if __name__ == "__main__":
    main()
