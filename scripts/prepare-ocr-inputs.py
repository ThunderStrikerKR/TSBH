"""Explicit OCR candidate acquisition; never install, execute or approve downloads."""
import argparse
import hashlib
import json
import os
import re
from pathlib import Path, PurePosixPath
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import urllib.parse
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
LOCK = ROOT / "security/ocr/requirements.lock"
PYTHON_URL = "https://www.python.org/ftp/python/3.11.9/python-3.11.9-embed-amd64.zip"
PIP_LOCK = ROOT / "security/auditor/win32-requirements.lock"
PIP_INPUT = "pip-wheel.whl"

def pip_spec():
    pins = re.findall(r"^pip==([A-Za-z0-9.]+) --hash=sha256:([a-f0-9]{64})$", PIP_LOCK.read_text(encoding="utf-8"), re.M)
    if len(pins) != 1:
        raise ValueError("Exactly one committed pip wheel pin required")
    version, sha = pins[0]
    return {"filename": f"pip-{version}-py3-none-any.whl", "sha256": sha, "source": "https://pypi.org/simple"}

def verify_pip(root, spec):
    path = root / PIP_INPUT
    if not regular(path) or digest(path) != spec["sha256"]:
        raise ValueError("Pinned pip wheel mismatch")

MODEL_BASE = "https://paddle-model-ecology.bj.bcebos.com/paddlex/official_inference_model/paddle3.0.0/"
MODELS = ("PP-OCRv5_mobile_det", "korean_PP-OCRv5_mobile_rec")
REQUIRED = {"inference.json", "inference.pdiparams", "inference.yml"}
MAX_MODEL = 128 * 1024 * 1024
MAX_DOWNLOAD = 256 * 1024 * 1024

def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

def regular(path):
    info = path.lstat()
    return stat.S_ISREG(info.st_mode) and not (
        getattr(info, "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0)
    )

def inventory(root, output):
    if root.is_symlink() or not root.is_dir():
        raise ValueError("Candidate must be a directory")
    root = root.resolve(strict=True)
    output = output.resolve()
    if output.is_relative_to(root):
        raise ValueError("Inventory must be outside the candidate")
    files = []
    for parent, dirs, names in os.walk(root, followlinks=False):
        for name in dirs:
            item = Path(parent) / name
            info = item.lstat()
            if not stat.S_ISDIR(info.st_mode) or (
                getattr(info, "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0)
            ):
                raise ValueError(f"Unexpected directory entry: {item.name}")
        for name in names:
            item = Path(parent) / name
            if not regular(item):
                raise ValueError(f"Unexpected file entry: {item.name}")
            files.append({"path": item.relative_to(root).as_posix(), "sha256": digest(item)})
    if not files:
        raise ValueError("Empty candidate")
    document = {"schemaVersion": 1, "files": sorted(files, key=lambda row: row["path"])}
    # Do not overwrite an existing review record, even if the tree changed.
    data = (json.dumps(document, indent=2) + "\n").encode("utf-8")
    if output.exists():
        # Rust and Python may serialize JSON keys in different orders.
        # Compare the complete document, including exact paths and hashes,
        # without modifying the original review record or its digest.
        if not regular(output) or json.loads(output.read_text(encoding="utf-8-sig")) != document:
            raise ValueError("Existing candidate inventory differs. Preserve it and review a new candidate.")
    else:
        with output.open("xb") as stream:
            stream.write(data)
    print(f"[CANDIDATE ONLY] {output}")
    print(f"[CANDIDATE SHA256] {digest(output)}")
    print("Review provenance and bytes independently. This is NOT an approval.")

def download(url, destination, max_bytes=MAX_DOWNLOAD):
    expected = urllib.parse.urlsplit(url)
    request = urllib.request.Request(url, headers={"User-Agent": "BANDO-HUB-OCR-candidate"})
    with urllib.request.urlopen(request, timeout=120) as response, destination.open("xb") as stream:
        final = urllib.parse.urlsplit(response.geturl())
        if final.scheme != "https" or final.hostname != expected.hostname or final.username or final.password:
            raise ValueError("Unexpected download redirect")
        total = 0
        while chunk := response.read(1024 * 1024):
            total += len(chunk)
            if total > max_bytes:
                raise ValueError("Candidate download exceeds size limit")
            stream.write(chunk)
        if not total:
            raise ValueError("Empty download")
    return {"url": url, "sha256": digest(destination), "bytes": total}

def extract_model(archive, destination):
    # Only copy three regular files; never extract archive-controlled paths,
    # symlinks, devices, or executable files to the filesystem.
    found = set()
    destination.mkdir(parents=True, exist_ok=False)
    with tarfile.open(archive, "r:*") as model:
        for member in model:
            relative = PurePosixPath(member.name)
            if relative.is_absolute() or ".." in relative.parts or "\\" in member.name:
                raise ValueError("Unsafe model archive path")
            if relative.name not in REQUIRED:
                continue
            if not member.isfile() or member.size <= 0 or member.size > MAX_MODEL or relative.name in found:
                raise ValueError("Invalid or duplicate required model file")
            source = model.extractfile(member)
            if source is None:
                raise ValueError("Unreadable model file")
            with source, (destination / relative.name).open("xb") as out:
                shutil.copyfileobj(source, out)
            if (destination / relative.name).stat().st_size != member.size:
                raise ValueError("Truncated model file")
            found.add(relative.name)
    if found != REQUIRED:
        raise ValueError("Model archive missing required files")

def prepare(destination):
    if sys.platform != "win32" or sys.version_info[:2] != (3, 11) or sys.maxsize <= 2**32:
        raise ValueError("Trusted Windows x64 CPython 3.11 is required")
    destination = destination.resolve()
    destination.parent.mkdir(parents=True, exist_ok=True)
    manifest = destination.with_name(destination.name + ".candidate.json")
    provenance = destination.with_name(destination.name + ".sources.json")
    spec = pip_spec()
    if destination.exists():
        if not manifest.is_file() or not provenance.is_file():
            raise ValueError("Incomplete previous candidate. Preserve it for review or use a new destination.")
        record = json.loads(provenance.read_text(encoding="utf-8"))
        if record.get("status") != "CANDIDATE_NOT_APPROVED" or record.get("requirementsSha256") != digest(LOCK):
            raise ValueError("Previous candidate belongs to different inputs. Preserve it and review a new candidate.")
        if record.get("pipWheel") != spec:
            raise ValueError("Previous candidate uses different pip inputs")
        verify_pip(destination, spec)
        # A repeated preparation request should not download hundreds of MB
        # again. Recheck the saved inventory; never treat it as approval.
        inventory(destination, manifest)
        print(f"[SOURCE REVIEW] {provenance}")
        return
    if manifest.exists() or provenance.exists():
        raise ValueError("Candidate review records already exist")
    with tempfile.TemporaryDirectory(prefix="ocr-inputs-", dir=destination.parent) as tmp:
        work = Path(tmp)
        tree = work / "inputs"
        tree.mkdir()
        sources = []
        sources.append(download(PYTHON_URL, tree / "python-embed.zip"))
        wheel = Path(sys.executable).parent.parent / "pip.zip"
        if not regular(wheel) or digest(wheel) != spec["sha256"]:
            raise ValueError("Trusted packaging pip wheel missing or changed")
        shutil.copyfile(wheel, tree / PIP_INPUT)
        verify_pip(tree, spec)
        shutil.copyfile(LOCK, tree / "requirements.lock")
        wheels = tree / "wheels"
        wheels.mkdir()
        # This only downloads wheels; the trusted interpreter runs pip,
        # not the candidate runtime or any candidate package code.
        subprocess.run([sys.executable, "-m", "pip", "--isolated",
                        "--disable-pip-version-check", "download",
                        "--index-url", "https://pypi.org/simple",
                        "--only-binary=:all:", "--require-hashes", "--no-cache-dir",
                        "--dest", str(wheels), "-r", str(LOCK)],
                       check=True, env={**os.environ, "PIP_CONFIG_FILE": os.devnull})
        for name in MODELS:
            archive = work / (name + ".tar")
            sources.append(download(MODEL_BASE + name + "_infer.tar", archive))
            extract_model(archive, tree / "models" / name)
        tree.rename(destination)
        provenance.write_text(json.dumps({
            "status": "CANDIDATE_NOT_APPROVED",
            "downloads": sources,
            "wheelSource": "https://pypi.org/simple",
            "pipWheel": spec,
            "requirementsSha256": digest(LOCK)
        }, indent=2) + "\n", encoding="utf-8")
    inventory(destination, manifest)
    print(f"[SOURCE REVIEW] {provenance}")

def self_test():
    import io
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp)
        tar = base / "model.tar"
        def write_tar(entries):
            with tarfile.open(tar, "w") as out:
                for name in entries:
                    item = tarfile.TarInfo(name)
                    item.size = 1
                    out.addfile(item, io.BytesIO(b"x"))
        write_tar([f"model/{name}" for name in sorted(REQUIRED)])
        target = base / "model"
        extract_model(tar, target)
        assert {p.name for p in target.iterdir()} == REQUIRED
        manifest = base / "candidate.json"
        inventory(target, manifest)
        inventory(target, manifest)
        # Rust serde_json orders object keys differently by default.
        original = json.loads(manifest.read_text(encoding="utf-8"))
        reordered = json.dumps(original, sort_keys=True, indent=2) + "\n"
        manifest.write_text(reordered, encoding="utf-8")
        before = manifest.read_bytes()
        inventory(target, manifest)
        assert manifest.read_bytes() == before
        (target / "inference.json").write_bytes(b"changed")
        try:
            inventory(target, manifest)
        except ValueError:
            pass
        else:
            raise AssertionError("Changed review record was overwritten")
        for n, entries in enumerate([
            ["../inference.json"],
            ["model/inference.json"],
            [f"model/{name}" for name in sorted(REQUIRED)] + ["other/inference.json"]
        ]):
            write_tar(entries)
            try:
                extract_model(tar, base / f"bad-{n}")
            except ValueError:
                pass
            else:
                raise AssertionError("Invalid model archive accepted")
    print("PASS: candidate inventory and model extraction guards")

def main():
    parser = argparse.ArgumentParser()
    modes = parser.add_subparsers(dest="mode", required=True)
    modes.add_parser("self-test")
    collect = modes.add_parser("prepare")
    collect.add_argument("destination", type=Path)
    manifest = modes.add_parser("inventory")
    manifest.add_argument("root", type=Path)
    manifest.add_argument("output", type=Path)
    args = parser.parse_args()
    if args.mode == "prepare":
        prepare(args.destination)
    elif args.mode == "inventory":
        inventory(args.root, args.output)
    else:
        self_test()

if __name__ == "__main__":
    main()
