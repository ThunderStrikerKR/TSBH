# OCR dependency audit inventory

`requirements.lock` now records the Windows x64 CPython 3.11 candidate inventory resolved and hash-verified in CI. It is not an approval of a packaged OCR runtime. Do not substitute an invented or incomplete lockfile.

Record each direct and transitive dependency as one line: exact package name, ==version, and one or more --hash=sha256: options with verified wheel hashes. Include PaddleOCR and PaddlePaddle. No URLs, credentials, local paths, pip options or customer data. The CI validates the format and audits the named versions without installing OCR. The release-time approved runtime metadata audit remains mandatory because this inventory alone cannot establish wheelhouse completeness, Python interpreter security, or artifact integrity.

Use the identical inventory in the independently approved offline OCR input directory.
