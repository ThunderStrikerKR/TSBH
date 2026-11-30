# Capture the actual foreground Windows EXE; do not use a mock egui context.
# Called ONLY by the isolated Release acceptance fixture while its child lives.
# Unsupported desktop sizes, focus or occlusion checks must not become PASS.
param(
    [Parameter(Mandatory=$true)][int]$AppProcessId,
    [Parameter(Mandatory=$true)][string]$OutputDirectory
)
$ErrorActionPreference = 'Stop'
# APPDATA/LOCALAPPDATA are intentionally isolated by the Rust fixture.
# Use framework cryptography directly; do not depend on PowerShell module discovery.
function Get-EvidenceSha256([string]$Path) {
    $stream = [System.IO.File]::OpenRead($Path)
    try {
        $sha = [System.Security.Cryptography.SHA256]::Create()
        try { return [System.BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','') }
        finally { $sha.Dispose() }
    } finally { $stream.Dispose() }
}
if (!(Test-Path -LiteralPath $OutputDirectory -PathType Container)) {
    New-Item -ItemType Directory -Path $OutputDirectory -ErrorAction Stop | Out-Null
}
trap {
    $manifestPath = Join-Path $OutputDirectory 'manifest.json'
    if (!(Test-Path -LiteralPath $manifestPath)) {
        [ordered]@{status='BLOCKED_CAPTURE';reason=$_.Exception.Message;sourceSha=$env:GITHUB_SHA} |
            ConvertTo-Json | Set-Content -LiteralPath $manifestPath -Encoding utf8
    }
    Write-Error $_ -ErrorAction Continue
    exit 1
}
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class BandoEvidenceWin32 {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)]
    public struct POINT { public int X,Y; }
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x,int y,int w,int hgt,uint flags);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int command);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,out RECT rect);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h,ref POINT point);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT point);
    [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h,uint flags);
}
'@
# Set the capture thread to per-monitor-aware V2 before screen/window calls.
# Unlike process-wide setup, this works if the host has already set its DPI mode.
if ([BandoEvidenceWin32]::SetThreadDpiAwarenessContext([IntPtr](-4)) -eq [IntPtr]::Zero) {
    throw 'Cannot establish per-monitor DPI awareness; physical pixel evidence unavailable'
}
$process = Get-Process -Id $AppProcessId -ErrorAction Stop
$process.Refresh()
$handle = $process.MainWindowHandle
if ($handle -eq [IntPtr]::Zero -or $process.MainWindowTitle -ne 'BANDO HUB') {
    throw 'Target is not the live BANDO HUB main window'
}
$desktop = [System.Windows.Forms.Screen]::FromHandle($handle).Bounds
$records = @()
function Get-ClientBounds {
    $rect = New-Object BandoEvidenceWin32+RECT
    $point = New-Object BandoEvidenceWin32+POINT
    if (![BandoEvidenceWin32]::GetClientRect($handle,[ref]$rect) -or
        ![BandoEvidenceWin32]::ClientToScreen($handle,[ref]$point)) {
        throw 'Cannot read physical client bounds'
    }
    return [System.Drawing.Rectangle]::new($point.X,$point.Y,($rect.Right-$rect.Left),($rect.Bottom-$rect.Top))
}
function Assert-Foreground([System.Drawing.Rectangle]$bounds) {
    if ([BandoEvidenceWin32]::GetForegroundWindow() -ne $handle) { throw 'BANDO HUB not foreground' }
    $currentScreen = [System.Windows.Forms.Screen]::FromHandle($handle).Bounds
    if (!$currentScreen.Contains($bounds)) { throw 'Client area is not entirely on screen' }
    # Check a distributed grid for overlapping top-level windows.
    foreach ($dx in @(2,[int]($bounds.Width/2),($bounds.Width-3))) {
        foreach ($dy in @(2,[int]($bounds.Height/2),($bounds.Height-3))) {
            $point = New-Object BandoEvidenceWin32+POINT
            $point.X = $bounds.X+$dx; $point.Y = $bounds.Y+$dy
            $at = [BandoEvidenceWin32]::WindowFromPoint($point)
            if ([BandoEvidenceWin32]::GetAncestor($at,2) -ne $handle) { throw 'Target client area is occluded' }
        }
    }
}
function Save-Capture([string]$label,[int]$width,[int]$height) {
    # Restoration and resizing target the isolated child only.
    [void][BandoEvidenceWin32]::ShowWindow($handle,9)
    if (![BandoEvidenceWin32]::SetWindowPos($handle,[IntPtr]::Zero,$desktop.X,$desktop.Y,$width,$height,0x40)) {
        throw 'Cannot resize BANDO HUB'
    }
    # SetWindowPos uses outer dimensions; compensate using measured client size.
    Start-Sleep -Milliseconds 350
    $bounds = Get-ClientBounds
    if (($bounds.Width -ne $width) -or ($bounds.Height -ne $height)) {
        $outerWidth = $width + ($width-$bounds.Width)
        $outerHeight = $height + ($height-$bounds.Height)
        if (![BandoEvidenceWin32]::SetWindowPos($handle,[IntPtr]::Zero,$desktop.X,$desktop.Y,$outerWidth,$outerHeight,0x40)) {
            throw 'Cannot achieve requested client size'
        }
    }
    [void][BandoEvidenceWin32]::SetForegroundWindow($handle)
    Start-Sleep -Milliseconds 750
    $bounds = Get-ClientBounds
    if ($bounds.Width -ne $width -or $bounds.Height -ne $height) { throw 'Requested client dimensions not achieved' }
    Assert-Foreground $bounds
    $image = [System.Drawing.Bitmap]::new($bounds.Width,$bounds.Height)
    $graphics = [System.Drawing.Graphics]::FromImage($image)
    try {
        $graphics.CopyFromScreen($bounds.X,$bounds.Y,0,0,$bounds.Size,[System.Drawing.CopyPixelOperation]::SourceCopy)
        Assert-Foreground $bounds
        $path = Join-Path $OutputDirectory "$label.png"
        $image.Save($path,[System.Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $graphics.Dispose(); $image.Dispose()
    }
    return [ordered]@{ label=$label; status='CAPTURED_NOT_REVIEWED'; width=$bounds.Width; height=$bounds.Height;
        x=$bounds.X; y=$bounds.Y; dpi=[BandoEvidenceWin32]::GetDpiForWindow($handle);
        png=(Split-Path -Leaf $path); sha256=(Get-EvidenceSha256 $path) }
}
foreach ($case in @(@{label='default-1920x1080';width=1920;height=1080},@{label='small-1440x900';width=1440;height=900})) {
    if ($desktop.Width -lt $case.width -or $desktop.Height -lt $case.height) {
        $records += [ordered]@{ label=$case.label; status='BLOCKED_DESKTOP_SIZE'; requestedWidth=$case.width; requestedHeight=$case.height }
    } else {
        try { $records += Save-Capture $case.label $case.width $case.height }
        catch { $records += [ordered]@{ label=$case.label;status='BLOCKED_CAPTURE';reason=$_.Exception.Message } }
    }
}
$process.Refresh()
if ($process.HasExited) { throw 'Target exited during evidence capture' }
$exe = $process.Path
$manifest = [ordered]@{
    status='CAPTURE_ONLY_NOT_VISUAL_PASS'; sourceSha=$env:GITHUB_SHA;
    exeSha256=(Get-EvidenceSha256 $exe);
    processId=$AppProcessId; desktopWidth=$desktop.Width; desktopHeight=$desktop.Height;
    capturedAt=[DateTimeOffset]::UtcNow.ToString('o'); captures=$records;
    remaining=@('review actual PNG pixels','locate actual buttons and modal controls','native input and SQLite save/reopen checks','seven visual criteria and DPI review')
}
$manifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'manifest.json') -Encoding utf8
$manifest | ConvertTo-Json -Depth 8 | Write-Host
if (@($records | Where-Object {$_.status -eq 'CAPTURED_NOT_REVIEWED'}).Count -ne 2) {
    throw 'Both requested actual desktop captures are required; see evidence manifest'
}
