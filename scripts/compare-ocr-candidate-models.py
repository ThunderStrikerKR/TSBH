"""Independent legacy comparison of official model TARs; no OCR execution/approval."""
import importlib.util
import json
from pathlib import Path
import sys
import tempfile

spec = importlib.util.spec_from_file_location(
    "legacy_candidate", Path(__file__).with_name("prepare-ocr-inputs.py")
)
legacy = importlib.util.module_from_spec(spec)
spec.loader.exec_module(legacy)


def compare(root):
    manifest = root.with_name(root.name + ".candidate.json")
    provenance = root.with_name(root.name + ".sources.json")
    original = manifest.read_bytes()
    legacy.inventory(root, manifest)
    if original != manifest.read_bytes():
        raise ValueError("Legacy comparison rewrote the candidate review")
    record = json.loads(provenance.read_text(encoding="utf-8"))
    if record["status"] != "CANDIDATE_NOT_APPROVED":
        raise ValueError("Only unapproved candidates are accepted")
    by_url = {row["url"]: row for row in record["downloads"]}
    if len(by_url) != len(record["downloads"]):
        raise ValueError("Duplicate source URL")
    with tempfile.TemporaryDirectory(prefix="ocr-model-compare-") as tmp:
        work = Path(tmp)
        for name in legacy.MODELS:
            url = legacy.MODEL_BASE + name + "_infer.tar"
            archive = work / (name + ".tar")
            downloaded = legacy.download(url, archive)
            if downloaded != by_url[url]:
                raise ValueError("Official model changed between independent downloads: " + name)
            destination = work / name
            legacy.extract_model(archive, destination)
            for filename in sorted(legacy.REQUIRED):
                source = root / "models" / name / filename
                if not legacy.regular(source) or legacy.digest(source) != legacy.digest(destination / filename):
                    raise ValueError("Rust/legacy model extraction mismatch: " + name + "/" + filename)
            print("MODEL PARITY:", name, downloaded["sha256"], downloaded["bytes"])
    print("PASS: both official TARs independently matched; candidate is NOT approved")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: compare-ocr-candidate-models.py INPUT_ROOT")
    compare(Path(sys.argv[1]))
