"""Compare candidate models to the official publisher's existing pinned revisions.

This check does not execute OCR, alter the candidate, or grant approval.
"""
import hashlib
import importlib.util
import json
from pathlib import Path
import sys
import tempfile

spec = importlib.util.spec_from_file_location(
    "pinned_model_source", Path(__file__).with_name("build-fresh-ocr.py")
)
pinned = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pinned)


def verify_models(candidate, independent):
    rows = []
    for name, (revision, weight_pin) in pinned.MODELS.items():
        for filename in pinned.REQUIRED:
            original = candidate / "models" / name / filename
            reference = independent / name / filename
            if not original.is_file() or original.is_symlink():
                raise ValueError("Missing or unsafe candidate model: " + str(original))
            actual = pinned.digest(original)
            expected = pinned.digest(reference)
            if actual != expected:
                raise ValueError("Pinned model bytes differ: " + name + "/" + filename)
            row = {"model": name, "revision": revision, "file": filename,
                   "sha256": actual, "bytes": original.stat().st_size}
            if filename == "inference.pdiparams":
                if actual != weight_pin:
                    raise ValueError("Pinned model weight mismatch: " + name)
            else:
                data = original.read_bytes()
                row["gitBlob"] = hashlib.sha1(
                    b"blob " + str(len(data)).encode("ascii") + b"\0" + data
                ).hexdigest()
            rows.append(row)
    return rows


def main(root, report):
    manifest = root.with_name(root.name + ".candidate.json")
    before = pinned.digest(manifest)
    # Reuse the existing immutable revision, official file size, Git blob and
    # independent weight SHA256 checks. No new trust pin from candidate bytes.
    with tempfile.TemporaryDirectory(prefix="ocr-pinned-model-review-") as tmp:
        reference = Path(tmp) / "models"
        pinned.install_models(reference)
        rows = verify_models(root, reference)
    document = json.loads(manifest.read_text(encoding="utf-8"))
    entries = {r["path"]: r["sha256"] for r in document["files"]}
    if len(entries) != len(document["files"]):
        raise ValueError("Duplicate candidate manifest path")
    for row in rows:
        key = "models/" + row["model"] + "/" + row["file"]
        if entries.get(key) != row["sha256"]:
            raise ValueError("Candidate manifest model hash differs: " + key)
        print("PINNED MODEL MATCH:", json.dumps(row, ensure_ascii=True, sort_keys=True))
    if pinned.digest(manifest) != before:
        raise ValueError("Candidate manifest changed during source comparison")
    result = {"status": "SOURCE_MATCH_NOT_APPROVED", "candidateManifestSha256": before,
              "files": rows}
    with report.open("x", encoding="utf-8", newline="\n") as out:
        json.dump(result, out, indent=2, sort_keys=True)
        out.write("\n")
    print("PASS: all six model files match official fixed revisions; candidate is NOT approved")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("Usage: verify-ocr-pinned-models.py INPUT_ROOT REPORT_JSON")
    main(Path(sys.argv[1]), Path(sys.argv[2]))
