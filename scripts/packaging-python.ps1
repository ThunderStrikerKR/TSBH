# Packaging-only CPython. No system installation, registry or PATH changes.
# The archive SHA256 is independently published by Qt's Python mirror:
# https://download.qt.io/development_releases/prebuilt/python/python-3.11.9-embed-amd64.zip.mirrorlist
. (Join-Path $PSScriptRoot "ocr-release-trust.ps1")

function Get-BandoPackagingDownload([string]$Url,[string]$Destination,[string]$Digest) {
    if (Test-Path -LiteralPath $Destination) {
        Assert-Sha256 $Destination $Digest
        return
    }
    $part = $Destination + "." + [guid]::NewGuid().ToString("N") + ".part"
    try {
        Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $part
        Assert-Sha256 $part $Digest
        if (Test-Path -LiteralPath $Destination) {
            Assert-Sha256 $Destination $Digest
        } else {
            [IO.File]::Move($part,$Destination)
        }
    } finally {
        if (Test-Path -LiteralPath $part) { Remove-Item -LiteralPath $part -Force }
    }
}

# pip-audit imports venv.EnvBuilder even in metadata-only mode. The
# embeddable distribution omits it. Restore only the matching standard
# library source module from a verified official source archive.
# SHA256 independently recorded by Buildroot:
# https://lists.buildroot.org/pipermail/buildroot/2024-August/761251.html
function Add-BandoPackagingVenv([string]$Python,[string]$Cache,[string]$WorkRoot) {
    $sourceDigest = '9b1e896523fc510691126c864406d9360a3d1e986acbda59cda57b5abda45b87'
    $source = Join-Path $Cache "Python-3.11.9.tar.xz"
    Get-BandoPackagingDownload "https://www.python.org/ftp/python/3.11.9/Python-3.11.9.tar.xz" $source $sourceDigest
    $verifiedSource = Join-Path $WorkRoot "Python-3.11.9.tar.xz"
    Copy-Item -LiteralPath $source -Destination $verifiedSource
    Assert-Sha256 $verifiedSource $sourceDigest
    $code = @'
import pathlib
import sys
import tarfile

destination = pathlib.Path(sys.executable).parent / "venv"
destination.mkdir(exist_ok=False)
with tarfile.open(sys.argv[1], "r:xz") as archive:
    member = archive.getmember("Python-3.11.9/Lib/venv/__init__.py")
    if not member.isfile() or not 0 < member.size < 1024 * 1024:
        raise RuntimeError("Invalid standard library venv source")
    with archive.extractfile(member) as source:
        data = source.read(member.size + 1)
    if len(data) != member.size:
        raise RuntimeError("Truncated standard library venv source")
    (destination / "__init__.py").write_bytes(data)
'@
    # Windows PowerShell 5.1 native argument quoting can alter a multiline
    # -c argument. Use a disposable script file instead.
    $restoreScript = Join-Path $WorkRoot "restore-venv.py"
    Set-Content -LiteralPath $restoreScript -Value $code -Encoding Ascii
    & $Python -I -B $restoreScript $verifiedSource
    if ($LASTEXITCODE -ne 0) { throw "Could not restore the standard library venv module." }
    & $Python -I -B -c "from venv import EnvBuilder; assert callable(EnvBuilder)"
    if ($LASTEXITCODE -ne 0) { throw "Standard library venv import verification failed." }
}

function Get-BandoPackagingPython([string]$RepoRoot,[string]$WorkRoot,[switch]$ForAudit) {
    $cache = Join-Path $RepoRoot "release\packaging-tools"
    New-Item -ItemType Directory -Path $cache -Force | Out-Null
    $archive = Join-Path $cache "python-3.11.9-embed-amd64.zip"
    $pythonDigest = '009d6bf7e3b2ddca3d784fa09f90fe54336d5b60f0e0f305c37f400bf83cfd3b'
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    Write-Host "[TOOLS] Preparing isolated, hash-pinned CPython 3.11.9 (no system install)."
    Get-BandoPackagingDownload "https://www.python.org/ftp/python/3.11.9/python-3.11.9-embed-amd64.zip" $archive $pythonDigest

    # Reuse the already committed and audited pip wheel pin, not mutable pip.pyz.
    $lock = Join-Path $RepoRoot "security\auditor\win32-requirements.lock"
    $pins = @((Get-Content -LiteralPath $lock) | Where-Object { $_ -match '^pip==[A-Za-z0-9.]+ --hash=sha256:[a-f0-9]{64}$' })
    if ($pins.Count -ne 1) { throw "Exactly one committed pip wheel pin is required." }
    $pin = [regex]::Match($pins[0],'^pip==([A-Za-z0-9.]+) --hash=sha256:([a-f0-9]{64})$')
    $version = $pin.Groups[1].Value
    $digest = $pin.Groups[2].Value
    $name = "pip-$version-py3-none-any.whl"
    $wheel = Join-Path $cache $name
    if (!(Test-Path -LiteralPath $wheel)) {
        $metadata = Invoke-RestMethod -Uri "https://pypi.org/pypi/pip/$version/json"
        $files = @($metadata.urls | Where-Object { $_.filename -ceq $name -and $_.digests.sha256 -ceq $digest })
        if ($files.Count -ne 1) { throw "Pinned pip wheel not found at PyPI." }
        $uri = [uri]$files[0].url
        if ($uri.Scheme -ne 'https' -or $uri.Host -ne 'files.pythonhosted.org' -or $uri.UserInfo -or $uri.Query -or $uri.Fragment) { throw "Unexpected pip download URL." }
        Get-BandoPackagingDownload $uri.AbsoluteUri $wheel $digest
    }
    Assert-Sha256 $wheel $digest

    # Always expand verified archive bytes into a new private work tree;
    # never execute a mutable cached or previously installed interpreter.
    if (Test-Path -LiteralPath $WorkRoot) { throw "Packaging tool work directory already exists." }
    New-Item -ItemType Directory -Path $WorkRoot | Out-Null
    $runtime = Join-Path $WorkRoot "python"
    $verifiedArchive = Join-Path $WorkRoot "python.zip"
    $verifiedWheel = Join-Path $WorkRoot "pip.zip"
    Copy-Item -LiteralPath $archive -Destination $verifiedArchive
    Copy-Item -LiteralPath $wheel -Destination $verifiedWheel
    Assert-Sha256 $verifiedArchive $pythonDigest
    Assert-Sha256 $verifiedWheel $digest
    Expand-Archive -LiteralPath $verifiedArchive -DestinationPath $runtime
    $site = Join-Path $runtime "Lib\site-packages"
    New-Item -ItemType Directory -Path $site -Force | Out-Null
    Expand-Archive -LiteralPath $verifiedWheel -DestinationPath $site
    @("python311.zip",".","Lib\site-packages") | Set-Content -LiteralPath (Join-Path $runtime "python311._pth") -Encoding Ascii
    $python = Join-Path $runtime "python.exe"
    & $python -I -B -c "import sys,struct; assert sys.version_info[:3]==(3,11,9) and struct.calcsize('P')==8"
    if ($LASTEXITCODE -ne 0) { throw "Isolated Python version verification failed." }
    & $python -I -B -m pip --version | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "Isolated pip verification failed." }
    if ($ForAudit) { Add-BandoPackagingVenv $python $cache $WorkRoot }
    return $python
}
