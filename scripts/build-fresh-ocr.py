"""Build a fresh OCR payload only from pinned upstream sources; no legacy tree."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import urllib.request
from urllib.parse import urlsplit
import zipfile

ROOT = Path(__file__).resolve().parents[1]
PYTHON_SHA = "009d6bf7e3b2ddca3d784fa09f90fe54336d5b60f0e0f305c37f400bf83cfd3b"
MODELS = {
    "PP-OCRv5_mobile_det": (
        "0d63e78e2b680928f6b1747d76a08db6e645efb7",
        "afa1820cb16c1fd0dad589d0f8b389139061c1ef6d68019685fd07be997dda5b"),
    "korean_PP-OCRv5_mobile_rec": (
        "c02ecaf1f22bfd1c618cce154fd19185b47e663a",
        "cac3e5f12cf04aaa77f6a5bc704e4e736ef2908476551891d84b41b4e9090462"),
}
REQUIRED = ("inference.json", "inference.yml", "inference.pdiparams")

def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

def fetch(url, maximum):
    request = urllib.request.Request(url, headers={"User-Agent": "BANDO-HUB-pinned-OCR"})
    with urllib.request.urlopen(request, timeout=120) as response:
        u = urlsplit(response.geturl())
        if u.scheme != "https" or u.username or u.password:
            raise ValueError("Unsafe model download redirect")
        data = response.read(maximum + 1)
        if not data or len(data) > maximum:
            raise ValueError("Invalid download size")
        return data

def verify_model_file(data, entry, weight_pin=None):
    if len(data) != entry["size"]:
        raise ValueError("Model file size differs from pinned revision")
    if weight_pin is not None:
        if entry.get("lfs", {}).get("oid") != weight_pin or hashlib.sha256(data).hexdigest() != weight_pin:
            raise ValueError("Model weights SHA256 mismatch")
    else:
        # Git blob identity returned by the official publisher at a fixed
        # revision, not by a mutable main branch or downloaded file.
        blob = hashlib.sha1(b"blob " + str(len(data)).encode("ascii") + b"\0" + data).hexdigest()
        if blob != entry["oid"]:
            raise ValueError("Model configuration Git blob mismatch")

def install_models(target):
    for name, (revision, weight_pin) in MODELS.items():
        base = "https://huggingface.co"
        repo = f"PaddlePaddle/{name}"
        rows = json.loads(fetch(f"{base}/api/models/{repo}/tree/{revision}", 1024 * 1024))
        folder = target / name
        folder.mkdir(parents=True, exist_ok=False)
        for filename in REQUIRED:
            entries = [row for row in rows if row.get("path") == filename and row.get("type") == "file"]
            if len(entries) != 1:
                raise ValueError("Required file absent from pinned model revision")
            data = fetch(f"{base}/{repo}/resolve/{revision}/{filename}", 128 * 1024 * 1024)
            verify_model_file(data, entries[0], weight_pin if filename.endswith(".pdiparams") else None)
            (folder / filename).write_bytes(data)

def main(target, python_archive, fingerprint):
    if sys.platform != "win32" or sys.version_info[:2] != (3, 11) or sys.maxsize <= 2**32:
        raise ValueError("Isolated Windows CPython 3.11 x64 required")
    if target.exists() or len(fingerprint) != 64 or any(c not in "0123456789abcdef" for c in fingerprint):
        raise ValueError("Invalid fresh target or identity")
    if digest(python_archive) != PYTHON_SHA:
        raise ValueError("Embedded Python archive SHA256 mismatch")
    target.mkdir(parents=True, exist_ok=False)
    runtime = target / "runtime"
    with zipfile.ZipFile(python_archive) as archive:
        archive.extractall(runtime)
    site = runtime / "Lib/site-packages"
    site.mkdir(parents=True)
    (runtime / "python311._pth").write_text("python311.zip\n.\nLib\\site-packages\nimport site\n", encoding="ascii")
    lock = ROOT / "security/ocr/requirements.lock"
    with tempfile.TemporaryDirectory(prefix="bando-ocr-wheels-") as tmp:
        # Use only the independently hash-pinned build interpreter and pip.
        # The assembled OCR interpreter is not executed until verification.
        env = {**os.environ, "PIP_CONFIG_FILE": os.devnull}
        command = [sys.executable, "-I", "-B", "-m", "pip", "--isolated", "--disable-pip-version-check"]
        subprocess.run(command + ["download", "--index-url", "https://pypi.org/simple",
            "--only-binary=:all:", "--require-hashes", "--no-cache-dir", "--dest", tmp, "-r", str(lock)],
            check=True, env=env)
        subprocess.run(command + ["install", "--no-index", "--find-links", tmp, "--only-binary=:all:",
            "--require-hashes", "--ignore-installed", "--no-compile", "--target", str(site), "-r", str(lock)],
            check=True, env=env)
    install_models(target / "models")
    (target / "bando-runtime-id.txt").write_text(fingerprint + "\n", encoding="ascii")
    (target / "bundle-info.json").write_text(json.dumps({
        "runtime": "Embedded CPython 3.11.9 x64", "models": list(MODELS),
        "employee_python_required": False, "provenance": "pinned-upstream-build",
        "modelRevisions": {name: item[0] for name, item in MODELS.items()}
    }, indent=2) + "\n", encoding="utf-8")
    print("[OCR] Fresh pinned-source runtime assembled.")

def self_test():
    data = b"fixture"
    blob = hashlib.sha1(b"blob 7\0fixture").hexdigest()
    verify_model_file(data, {"size": 7, "oid": blob})
    pin = hashlib.sha256(data).hexdigest()
    verify_model_file(data, {"size": 7, "lfs": {"oid": pin}}, pin)
    for entry, expected in [({"size": 7, "oid": "wrong"}, None),
                            ({"size": 7, "lfs": {"oid": pin}}, "wrong")]:
        try:
            verify_model_file(data, entry, expected)
        except ValueError:
            continue
        raise AssertionError("Unverified model accepted")
    print("PASS: pinned model identity verification")

if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
    else:
        main(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3])
