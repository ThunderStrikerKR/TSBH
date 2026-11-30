"""Validate the committed OCR lock and compare actual wheel metadata without importing OCR."""
import argparse
from email.parser import BytesParser
from pathlib import Path
import re
import sys
import tempfile
import zipfile

REQUIREMENT = re.compile(
    r"([A-Za-z0-9][A-Za-z0-9_.-]*)==([A-Za-z0-9][A-Za-z0-9_.+-]*)"
    r"(?:\s+--hash=sha256:[A-Fa-f0-9]{64})+"
)
ZIP_SITE = "ocr/runtime/Lib/site-packages/"

def normalize(name):
    return re.sub(r"[-_.]+", "-", name).lower()

def read_lock(path):
    packages = {}
    for number, raw in enumerate(path.read_text(encoding="utf-8-sig").splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        match = REQUIREMENT.fullmatch(line)
        if not match:
            raise ValueError(f"Invalid exact, hashed requirement at line {number}")
        name = normalize(match[1])
        if name in packages:
            raise ValueError(f"Duplicate dependency at line {number}")
        packages[name] = match[2]
    if not {"paddleocr", "paddlepaddle"} <= packages.keys():
        raise ValueError("OCR inventory must include both PaddleOCR and PaddlePaddle")
    return packages

def metadata_inventory(records):
    packages = {}
    for raw in records:
        header = BytesParser().parsebytes(raw, headersonly=True)
        names = header.get_all("Name", [])
        versions = header.get_all("Version", [])
        if len(names) != 1 or len(versions) != 1 or not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]*", names[0]):
            raise ValueError("Invalid installed wheel metadata")
        name = normalize(names[0])
        if name in packages:
            raise ValueError(f"Duplicate installed dependency: {name}")
        packages[name] = versions[0]
    return packages

def directory_metadata(site):
    for entry in site.iterdir():
        if entry.name.lower().endswith(".egg-info"):
            raise ValueError("Expected wheel metadata, not legacy egg metadata")
        if entry.name.lower().endswith(".dist-info"):
            yield (entry / "METADATA").read_bytes()

def zip_metadata(path):
    with zipfile.ZipFile(path) as archive:
        folders = set()
        metadata = {}
        for entry in archive.infolist():
            if not entry.filename.startswith(ZIP_SITE):
                continue
            parts = entry.filename[len(ZIP_SITE):].split("/")
            folder = parts[0]
            if folder.lower().endswith(".egg-info"):
                raise ValueError("Expected wheel metadata, not legacy egg metadata")
            if not folder.lower().endswith(".dist-info"):
                continue
            folders.add(folder)
            if len(parts) == 2 and parts[1] == "METADATA":
                if folder in metadata:
                    raise ValueError("Duplicate ZIP wheel metadata")
                metadata[folder] = entry
        if folders != metadata.keys():
            raise ValueError("Missing ZIP wheel metadata")
        for entry in metadata.values():
            yield archive.read(entry)

def assert_inventory(expected, actual):
    missing = sorted(expected.keys() - actual.keys())
    extra = sorted(actual.keys() - expected.keys())
    different = sorted(name for name in expected.keys() & actual.keys() if expected[name] != actual[name])
    if missing or extra or different:
        raise ValueError(f"OCR dependency inventory mismatch: missing={missing}, extra={extra}, version={different}")

def self_test():
    # Existing dependency CI checks a tiny metadata-only synthetic wheel tree and ZIP.
    expected = {"paddleocr": "3.2.0", "paddlepaddle": "3.2.0"}
    with tempfile.TemporaryDirectory(prefix="bando-ocr-inventory-") as tmp:
        root = Path(tmp)
        site = root / "site"
        site.mkdir()
        for name, version in expected.items():
            folder = site / f"{name}-{version}.dist-info"
            folder.mkdir()
            (folder / "METADATA").write_text(f"Name: {name}\nVersion: {version}\n\n", encoding="ascii")
        assert_inventory(expected, metadata_inventory(directory_metadata(site)))
        archive = root / "baseline.zip"
        with zipfile.ZipFile(archive, "w") as out:
            for entry in site.glob("*.dist-info/METADATA"):
                out.write(entry, ZIP_SITE + entry.relative_to(site).as_posix())
        assert_inventory(expected, metadata_inventory(zip_metadata(archive)))
        for wrong in (
            {"paddleocr": "3.2.0"},
            {**expected, "unexpected": "1"},
            {**expected, "paddleocr": "0"},
        ):
            try:
                assert_inventory(expected, wrong)
            except ValueError:
                continue
            raise AssertionError("Inventory mismatch was accepted")
        print("PASS: installed and ZIP metadata inventory; missing, extra and wrong versions rejected.")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("lock", type=Path)
    target = parser.add_mutually_exclusive_group()
    target.add_argument("--site-packages", type=Path)
    target.add_argument("--baseline-zip", type=Path)
    target.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    try:
        expected = read_lock(args.lock)
        if args.site_packages:
            assert_inventory(expected, metadata_inventory(directory_metadata(args.site_packages)))
        elif args.baseline_zip:
            assert_inventory(expected, metadata_inventory(zip_metadata(args.baseline_zip)))
        elif args.self_test:
            self_test()
    except (OSError, ValueError, zipfile.BadZipFile) as exc:
        print(f"BLOCKED: {exc}", file=sys.stderr)
        return 1
    print(f"Validated {len(expected)} exact hashed package entries; completeness requires independent wheelhouse review.")
    return 0

if __name__ == "__main__":
    sys.exit(main())
