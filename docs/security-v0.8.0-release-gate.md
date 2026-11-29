# v0.8.0 release security gate (round 170)

Status: BLOCKED. This branch is not merged to main. Current status below supersedes historical entries retained for traceability. No operating database, actual OCR runtime, release ZIP or user data was accessed in this review.

## Integration status (round 177)

- Integration branch based on main `ceae0fc`; M01–02 scoped Windows regression passed at `26b3cd7`; M03–04 compiled and scoped regression passed at `d7a8e6c`, actual OCR inference pending.
- M05–09: preserve direct EXE launch and mapped product images; reuse independent OCR approval; apply the already reviewed Rust lockfiles and dependency boundary fixes; Release HTTP disabled, debug redirect disabled. Integrated CI and actual package execution not yet verified. Remaining workflow integration, latest main reconciliation and operational acceptance remain open. BLOCKED.

- M05–09 regression/audit checkpoint: `e5004ea` completed all six jobs; 401 existing work regression executions plus 45 security regression executions, no failures or ignored executions in reported test summaries. Native lock fetch and audits succeeded; actual portable OCR, release package and Tauri locked build remain pending.
- M10–14: retain latest main workflow test lists and dispatch/PR policy; pin actions, disable checkout credential persistence, enforce existing committed locks on the three native modules. Four scoped workflows also accept integration-branch pushes for validation. Candidate resolver workflows stay manual-only; Dependabot config staged, repository settings not verified. Final CI and latest main reconciliation pending.

## Historical security branch status (round 177)

- Verified CI baseline: `ac808be`, five successful jobs including 31 distinct Windows scoped regressions, no known Python findings. Earlier `e20a0ed` eight jobs passed. These are not release build or operational acceptance evidence.
- SEC-01/03/05: CI scope verified; SEC-02 local gate execution remains open. SEC-04/08: configuration prepared; repository settings and branch protection still inaccessible. SEC-06: scoped code and synthetic checks, operational ACLs and retention/runtime review outstanding. SEC-07: no injection found in inspected paths, not a complete proof. SEC-09: Release guard and debug redirect code present, direct Release/HTTP behavior not tested.
- SEC-10–15: approved OCR, isolated real backup restore, Windows release acceptance, latest main integration, incident response and final approval remain open.
- A01–04: candidate resolution workflows manual-only; regular dependency CI now on main/security pushes and PRs to main, using the default PR merge checkout, no write permissions or deployment secrets. Gitleaks scans fork PR heads without executing PR code. Portable acceptance uses the existing verifier and independent approval of an existing artifact, not automatic runtime generation or cache trust. No new scanner layers.
- A05: reuse unchanged approved runtime/manifest; fix native stderr capture for Windows PowerShell. Actual gate execution remains open. A06: no new XLSX limits; validate existing normal workload tests, including 5,000-row aggregate, and retain real-file compatibility as an acceptance check. A07: this current-state section supersedes historical notes; OCR README updated.
- A08: do not merge yet. Latest main integration and all overlapping source/lock changes must be reviewed separately. No source engine change in A01–07. New CI execution pending.

## Preconditions on a trusted Windows x64 build computer

- Use an isolated checkout of this branch. Fetch the complete history and all relevant refs; a shallow or partial history does not establish a complete Gitleaks scan. Keep scan output local and redacted. If a leak is found, revoke/rotate the credential and handle any history cleanup separately; never automatically rewrite main.
- Install trusted, independently verified Git, Rust/MSVC, Gitleaks, cargo-audit and x64 CPython 3.11 (py.exe). The pip-audit runner installs its committed hash-locked environment. Tool installation provenance remains an operator responsibility.
- Use the already tracked egui and shared data-access Cargo.lock files with --locked. Do not regenerate them for ordinary releases or substitute the Tauri lockfile. Review changes only when dependencies change; a clean checkout is required.
- Prepare the OCR inputs on an isolated build machine. Acquire Python embed x64 ZIP, pinned pip.pyz, pinned wheelhouse (all transitive wheels), the exact hash-locked requirements and Korean detection/recognition models from reviewed sources. Verify provenance and hashes independently before approving the input manifest. No hash is supplied here without evidence.
- The offline preparation script accepts BANDO_OCR_INPUT_DIR, BANDO_OCR_INPUT_MANIFEST and BANDO_OCR_INPUT_SHA256. Input root contains python-embed.zip, pip.pyz, requirements.lock, wheels/, models/. Each non-comment lock line must be name==version followed by one or more --hash=sha256:<64 hex> entries on the same line. No remote URLs, unconstrained dependencies or automatic network downloads.
- A prepared OCR candidate is not automatically trusted. Review it, verify the exact full file inventory, and approve the output manifest independently, before running its Python. Do not generate approval automatically during packaging. Keep private approval inputs outside the tree, in a trusted directory not writable by untrusted users. Store the manifest as JSON with schemaVersion=1 and files=[{path:"runtime/example",sha256:"<64 hex>"}]; paths use forward slashes. The example is illustrative, not a valid approval. Obtain the manifest SHA256 independently through a trusted channel. Reject unexpected, missing or modified files, private data patterns and reparse points. The strict file policy may need a narrowly reviewed exception for legitimate package files; do not bypass it.
- Set BANDO_OCR_RUNTIME_DIR to the approved runtime (or use release/ocr), BANDO_OCR_APPROVAL_MANIFEST to the independent manifest path and BANDO_OCR_APPROVAL_SHA256 to its verified hash. Keep approved trees read-only to other users. Run PACKAGE_WINDOWS_EGUI.cmd. Missing approval, failed audit, failed locked build, failed synthetic backup/integrity tests, or failed relocated OCR verification blocks ZIP publication. No automatic download fallback.

## Backup and Windows acceptance

The gate executes synthetic backup/restore regressions using the existing bando-data-access backup_service tests. Those tests do not establish that a real operating backup can be restored. Before deployment, close the current app, back up production data including the separate preview/learning DB and SQLite sidecars as appropriate (prefer the app's verified SQLite backup for the live DB), retain the previous EXE, verify a restore on an isolated copy, and document the outcome without publishing any private files. Do not restore into the live DB as a test. Verify the version, OCR, reception, settings, Excel, factory reply, and settlement on a Windows test system using synthetic data. Deliver the ZIP SHA256 independently. Do not treat a package hash as code signing.

## Historical initial seven required items (superseded by current status)

1. OCR input integrity: offline verified input gate added; independently sourced inputs and approval still missing.
2. OCR cache trust: exact inventory checks before copying, after staging, and after extracting the ZIP; synthetic tests added but not executed in the chat environment.
3. Rust lock: --locked and tracked locks required; both genuine lockfile paths now present on security branch; locked fetch/audit results remain pending.
4. Dependency scan: cargo-audit and pip-audit release gate plus read-only dependency audit CI added; no scan result yet.
5. Git protection: sidecar ignore rules and redacted Gitleaks gate added; actual full-history scan not executed.
6. Backup: synthetic regression gate added; actual test run and isolated production-backup restore not executed.
7. Packaging: gated release build and extraction verification in code; Windows execution not performed.

Release decision: BLOCKED until evidence is collected. Do not merge or publish on the basis of code changes alone.

## Historical initial read-only dependency audit CI

The security-dependency-audit workflow runs on this branch's pushes and its same-repository PR to main. It audits both committed Cargo locks independently after locked Windows-target fetch. OCR Python audit requires the committed, reviewed security/ocr/requirements.lock and never installs the OCR packages. A missing inventory, invalid lock, scanner failure or reported vulnerability fails the relevant job. The workflow does not publish releases, write to the repository or access production data. Scanner direct versions are pinned; pip-audit's own transitive installer dependencies are not yet hash-locked. Actual approved OCR runtime metadata audit and independent integrity approval remain mandatory at release time. No CI success is asserted until execution evidence is retrieved.

## Round 177 — SEC-01 to SEC-05 follow-up

- SEC-01: baseline commit `7ef4126e73db1e2a81ade8683515484f504ee691` has five successful check runs: both Rust audits, Python audit, Windows XLSX/DB/private-storage regressions, and strict reachable Git history audit. Evidence: https://github.com/ThunderStrikerKR/TSBH/actions/runs/46138044646 and https://github.com/ThunderStrikerKR/TSBH/actions/runs/46138044635. This is historical evidence, not a pass for later commits or a release ZIP.
- SEC-02: Windows release gate now requires Gitleaks 8.30.1, fetches public heads and tags into a temporary bare repo, requires the selected release commit in fetched history, and uses the same strict config, empty ignore list, redaction and full-history flags as CI. No history rewrite, push or project checkout. The Windows gate has not yet been executed.
- SEC-03: nine existing synthetic backup/restore tests were identified in `crates/bando-data-access/src/backup_service.rs`. CI and release gate require at least nine actually passing tests, zero failed and zero ignored; pending execution of the updated checks. This is not a real production backup restore.
- SEC-04: weekly Cargo and GitHub Actions version-update config prepared for active native crates. Dependabot configuration is only effective when present on the default branch; no merge or account setting change is authorized here. Alerts and security updates activation could not be read through the available repository API.
- SEC-05: direct pip-audit version is pinned, but transitive installer hashes remain unresolved. Do not invent hashes or claim the toolchain is fully locked. A reviewed lock generated from a trusted resolver and verified installation with `--require-hashes` remain required to close this item.

Release remains BLOCKED; independent OCR input/output approval, actual Windows packaging, isolated production-backup restore, current CI evidence and integration remain outstanding. No operating data was accessed.

### Follow-up on a45c328

- CI evidence: four of five jobs passed. Windows XLSX (11), database path (7) and private storage (3) tests passed. The new backup check correctly blocked because the filter selected zero tests: the real module is `backup_service::operational_backup_tests`, not `backup_service::tests`. Both filters corrected, minimum nine unchanged.
- Readback also found duplicated script sections caused by string substitution in the preceding Windows gate edit. Reconstructed the gate from the original and intended strict scan block, then added a non-executing PowerShell parser check to CI. Actual Windows gate execution remains outstanding.
- SEC-05 remains open until independently reviewed pip-audit installer hashes are available. No approval inferred from the previous dependency audit.

### SEC-05 lock integration

Candidate commit `eca49a0f371b1e89cab7adafcd1576991e23d667` passed seven checks, including Linux and Windows resolution jobs: https://github.com/ThunderStrikerKR/TSBH/actions/runs/46263608564. Each resolved 29 packages from PyPI, downloaded and verified SHA256 and wheel identity, then resolved offline without installing candidate code. Versions match across platforms; three platform-specific wheel hashes differ. The two committed locks reproduce those job logs exactly apart from the source comment. This is provenance evidence, not an independent review of upstream package source.
The existing Python dependency audit, OCR candidate audit, and Windows release gate now invoke one isolated, hash-required installer/runner. It uses trusted x64 CPython 3.11, verifies installed dependency consistency, and audits the auditor lock itself before auditing the target. No unlocked fallback. Windows CI also exercises the Windows lock. A trusted Python installation and network access to PyPI and the audit service are required for the release gate; no production OCR code is started by this step. Actual installation CI and real release execution remain pending; release remains BLOCKED.

### SEC-06 / D01–03 follow-up

- D01: internal egui factory originals are written under the existing private-directory ACL policy and protected before bytes are written or an existing file is reused. Approval reads apply the same protection. External exchange/export folders are intentionally untouched. Shared backup code rejects substituted backup directories and non-regular files before writes, list, restore or pruning; no retention change. Existing backup/restore and factory archive regression cases extended. Existing production DB/backup ACLs, historical archives not accessed by the new path, and legacy Tauri writes still require operational account/ACL inspection; do not blindly change the entire operating directory.
- D02: OCR input/output uses memory pipes; runtime cache/temp directories are protected and removed on ordinary exit. Non-ASCII public staging contains public model files only. A crash may leave files; no verified customer data persistence in that case. No automatic stale-folder deletion introduced without active-process safety or runtime evidence.
- D03: automatic daily backups retain 30 calendar days, first actual monthly, manual and pre-restore copies remain; learning and immutable receipt data are intentionally retained. No automatic deletion or retention change without approved policy. Console output review found error forwarding; no confirmed raw order dump in examined paths. Full runtime logging and retention verification remains open.
- D04–06: commit e20a0ed passed all eight jobs; all 20 workflows declare read-only contents, all 71 action references are SHA-pinned, all 28 checkout steps disable persistent credentials. Main-only workflows await integration validation. SEC-05 commit 470896a passed six jobs including both locked auditor installations. No actual production data accessed.
Release remains BLOCKED. New D01 regression execution pending.

### SEC-09 / D08–09 — release transport boundary

- Repository API contract states no deployed server; packaged launcher selects local. Direct executable startup previously accepted an explicit HTTP environment setting even in Release. Release now excludes the HTTP adapter module and rejects HTTP mode without local fallback. Debug adapter remains available for synthetic contract testing only; it refuses all redirects. No API server, authentication subsystem, arbitrary JSON size ceiling or additional dependency introduced. The debug-only response size limit must be defined against real server response contracts before remote production is enabled. Cargo dependencies and locks unchanged; this is not a claim that all networking dependencies have been removed.
- D01 commit ac7089c passed five jobs, including 31 distinct scoped Windows regressions. Actual operational ACLs, Windows reparse-point fixture coverage and retention/runtime evidence remain open. New release-mode guard requires locked Windows release compilation and startup validation in SEC-12/13. Release remains BLOCKED.
