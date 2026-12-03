"""Review one independently downloaded runtime; compile source, never execute it.

The separately reviewed immutable ZIP and manifest hashes bind every source
and cache byte to the prior independent wheel/CPython and wrapper review.
This is evidence only, not approval or permission to run the runtime.
"""
import hashlib
import importlib._bootstrap_external as bootstrap
import importlib.util
import json
import pathlib
import re
import struct
import sys
import zipfile

def check(request, archive):
    if sys.version_info[:3] != (3, 11, 9) or sys.flags.optimize:
        raise ValueError("Exact CPython 3.11.9 compiler required")
    if request["schemaVersion"] != 1 or request["purpose"] != "STATIC_BYTECODE_COMPARISON_ONLY":
        raise ValueError("Wrong review request")
    if not re.fullmatch(r"[0-9a-f]{64}", request["runtimeArtifactSha256"]):
        raise ValueError("Invalid immutable artifact digest")
    if archive.stat().st_size != request["runtimeArtifactBytes"]:
        raise ValueError("Artifact size differs")
    with archive.open("rb") as src:
        if hashlib.file_digest(src, "sha256").hexdigest() != request["runtimeArtifactSha256"]:
            raise ValueError("Artifact SHA256 differs")
    matched, mismatched = 0, []
    with zipfile.ZipFile(archive) as z:
        manifest = z.read("candidate.json")
        if hashlib.sha256(manifest).hexdigest() != request["manifestSha256"]:
            raise ValueError("Independent runtime review manifest differs")
        rows = json.loads(manifest)["files"]
        entries = {row["path"]: row["sha256"] for row in rows}
        if len(entries) != len(rows) or len(rows) != request["runtimeFileCount"]:
            raise ValueError("Unexpected manifest count")
        if len(z.namelist()) != len(set(z.namelist())):
            raise ValueError("Duplicate ZIP path")
        prefix = "runtime/Lib/site-packages/"
        cache = [p for p in entries if p.endswith(".pyc") and p.startswith(prefix)]
        if len(cache) != request["generatedBytecodeCount"]:
            raise ValueError("Unexpected bytecode count")
        for p in cache:
            m = re.fullmatch(r"(.+)/__pycache__/([^/]+)\.cpython-311\.pyc", p)
            if m is None:
                raise ValueError("Unexpected cache path: " + p)
            source_name = m[1] + "/" + m[2] + ".py"
            if source_name not in entries:
                raise ValueError("Missing previously reviewed source: " + source_name)
            source = z.read("ocr/" + source_name)
            cache_bytes = z.read("ocr/" + p)
            if (hashlib.sha256(source).hexdigest() != entries[source_name]
                or hashlib.sha256(cache_bytes).hexdigest() != entries[p]):
                raise ValueError("Reviewed source/cache hash differs")
            if len(cache_bytes) < 16 or cache_bytes[:4] != importlib.util.MAGIC_NUMBER:
                raise ValueError("Unexpected cache magic: " + p)
            flags, mtime, length = struct.unpack("<III", cache_bytes[4:16])
            if flags != 0 or length != len(source):
                raise ValueError("Unexpected cache header: " + p)
            # Preserve the exact recorded compiler filename; compile() never
            # imports or runs the reviewed source. No marshal.loads on a cache.
            filename = request["sourceFilenamePrefix"] + source_name[len(prefix):]
            code = compile(source, filename, "exec", dont_inherit=True, optimize=0)
            expected = bootstrap._code_to_timestamp_pyc(code, mtime, length)
            if expected == cache_bytes:
                matched += 1
            else:
                mismatched.append(p)
    result = {"status": "STATIC_MATCH_NOT_APPROVED" if not mismatched else "STATIC_MISMATCH",
              "runtimeArtifactSha256": request["runtimeArtifactSha256"],
              "manifestSha256": request["manifestSha256"],
              "compiler": ".".join(map(str, sys.version_info[:3])),
              "matched": matched, "mismatched": len(mismatched),
              "mismatchPaths": mismatched}
    return result

if __name__ == "__main__":
    request = json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
    result = check(request, pathlib.Path(sys.argv[2]))
    pathlib.Path(sys.argv[3]).write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print({k: v for k, v in result.items() if k != "mismatchPaths"})
    if result["mismatched"]:
        print("Bytecode differs; first paths:", result["mismatchPaths"][:10])
        sys.exit(1)
    print("PASS: static compiled bytecode identity, not runtime approval")
