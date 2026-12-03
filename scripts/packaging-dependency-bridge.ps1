param([Parameter(Mandatory=$true)][string]$WorkRoot,[Parameter(Mandatory=$true)][string]$Source,[switch]$Baseline,[switch]$Audit)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($Baseline -and $Audit) { throw 'Cannot run full auditor on baseline ZIP.' }
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
. (Join-Path $PSScriptRoot 'packaging-python.ps1')
$tool = Get-BandoPackagingPython $repo $WorkRoot -ForAudit:$Audit
$validator = Join-Path $repo 'scripts/validate-ocr-audit-lock.py'
$lock = Join-Path $repo 'security/ocr/requirements.lock'
if ($Baseline) { & $tool -I -B $validator $lock --baseline-zip $Source }
else { & $tool -I -B $validator $lock --site-packages (Join-Path $Source 'runtime/Lib/site-packages') }
if ($LASTEXITCODE -ne 0) { throw 'OCR dependency inventory mismatch.' }
if ($Audit) {
    & $tool -I -B (Join-Path $repo 'scripts/run-locked-auditor.py') --site-packages (Join-Path $Source 'runtime/Lib/site-packages')
    if ($LASTEXITCODE -ne 0) { throw 'Locked OCR auditor failed.' }
}
exit 0
