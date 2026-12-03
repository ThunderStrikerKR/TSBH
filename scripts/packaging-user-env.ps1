param([Parameter(Mandatory=$true)][ValidateSet('BANDO_OCR_RUNTIME_DIR','BANDO_OCR_APPROVAL_MANIFEST','BANDO_OCR_APPROVAL_SHA256')][string]$Name)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
[Environment]::GetEnvironmentVariable($Name,'User')
