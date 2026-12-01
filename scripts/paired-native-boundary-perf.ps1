$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = (Resolve-Path '.').Path
$baseline = Join-Path $root 'baseline'
$candidate = Join-Path $root 'candidate'
$harness = Join-Path $root 'harness/scripts/paired-native-boundary-perf.rs'
$baselineSha = (& git -C $baseline rev-parse HEAD).Trim()
$candidateSha = (& git -C $candidate rev-parse HEAD).Trim()
if ($baselineSha -ne '5945257b39f4de191602778d8f9fc16d9fcfee5e') { throw 'Unexpected baseline' }
if ($candidateSha -ne $env:BANDO_PAIRED_HEAD) { throw 'Unexpected candidate' }
Write-Host "PAIRED_SOURCE baseline=$baselineSha candidate=$candidateSha"
rustc -Vv
$target = Join-Path $candidate 'egui-app/target'
$env:CARGO_TARGET_DIR = $target
$bins = @{}
$testName = 'business_state::paired_native_boundary_perf::compare_native_boundaries'
function Run-TestProcess($exe, $arguments, $label) {
    $stdout = Join-Path $env:RUNNER_TEMP "paired-$label.stdout.log"
    $stderr = Join-Path $env:RUNNER_TEMP "paired-$label.stderr.log"
    $proc = Start-Process -FilePath $exe -ArgumentList $arguments -NoNewWindow -Wait -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    $out = @(Get-Content -LiteralPath $stdout)
    Get-Content -LiteralPath $stderr | Write-Host
    $out | Write-Host
    if ($proc.ExitCode -ne 0) { throw "Benchmark process failed: $label ($($proc.ExitCode))" }
    return $out
}
foreach ($version in @('baseline','candidate')) {
    $checkout = Join-Path $root $version
    $source = Join-Path $checkout 'egui-app/src/business_state.rs'
    # The production Release binary is a GUI-subsystem executable. Only the
    # injected test binary in the disposable checkout needs console output.
    $entry = Join-Path $checkout 'egui-app/src/main.rs'
    $entryText = [IO.File]::ReadAllText($entry)
    $gui = '#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]'
    $testConsole = '#![cfg_attr(all(target_os = "windows", not(debug_assertions), not(test)), windows_subsystem = "windows")]'
    if (!$entryText.Contains($gui)) { throw "Expected Release subsystem declaration: $version" }
    [IO.File]::WriteAllText($entry, $entryText.Replace($gui, $testConsole), [Text.UTF8Encoding]::new($false))
    Copy-Item -LiteralPath $harness -Destination (Join-Path $checkout 'egui-app/src/paired_native_boundary_perf.rs')
    Add-Content -LiteralPath $source -Encoding utf8 -Value @'

#[cfg(all(test,windows,not(debug_assertions)))]
#[path="paired_native_boundary_perf.rs"]
mod paired_native_boundary_perf;
'@
    $manifest = Join-Path $checkout 'egui-app/Cargo.toml'
    $log = Join-Path $env:RUNNER_TEMP "paired-$version-build.log"
    $messages = & cargo test --locked --release --no-default-features --manifest-path $manifest --bin bando-hub-egui --no-run --message-format=json 2> $log
    $code = $LASTEXITCODE
    Get-Content -LiteralPath $log -Tail 25 | Write-Host
    if ($code -ne 0) { $messages | Write-Host; throw "Benchmark build failed: $version ($code)" }
    $executables = @($messages | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object {
        $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'bando-hub-egui' -and $_.profile.test -and $_.executable
    } | ForEach-Object { $_.executable })
    if ($executables.Count -ne 1) { throw "Expected one test executable: $version" }
    $dest = Join-Path $env:RUNNER_TEMP "paired-$version.exe"
    Copy-Item -LiteralPath $executables[0] -Destination $dest
    $listed = @(Run-TestProcess $dest @('--list') "$version-list")
    if (@($listed | Where-Object { $_ -eq "${testName}: test" }).Count -ne 1) { throw "Expected benchmark test missing: $version" }
    $bins[$version] = $dest
}
$rows = [System.Collections.Generic.List[object]]::new()
foreach ($case in @('P01_acl','P01_preview','P02_path','P03_reply_open','P04_read','P04_shipping')) {
    $env:BANDO_PAIRED_CASE = $case
    for ($round=0; $round -lt 15; $round++) {
        # Alternate the order in the same runner to reduce drift; fresh process
        # and independently seeded isolated fixtures for every sample.
        $order = if ($round % 2 -eq 0) { @('baseline','candidate') } else { @('candidate','baseline') }
        foreach ($version in $order) {
            $exe = $bins[$version]
            $output = @(Run-TestProcess $exe @($testName,'--exact','--nocapture','--test-threads=1') "$case-$round-$version")
            if (-not ($output | Where-Object { $_ -match 'test result: ok\. 1 passed; 0 failed; 0 ignored;' })) { throw "Benchmark did not execute exactly one successful test: $case $version" }
            $lines = @($output | ForEach-Object { "$_" } | Where-Object { $_ -match 'PAIRED_PERF=' })
            if ($lines.Count -ne 1) { throw "Missing benchmark marker: $case $version" }
            $line = $lines[0]
            $sample = $line.Substring($line.IndexOf('PAIRED_PERF=') + 'PAIRED_PERF='.Length) | ConvertFrom-Json
            if ($sample.case -ne $case -or $sample.wall_ns -le 0 -or $sample.peak_working_set_bytes -le 0) { throw 'Invalid measurement' }
            $sample | Add-Member version $version
            $sample | Add-Member round $round
            $sample | Add-Member cpu_100ns ([long]$sample.user_cpu_100ns + [long]$sample.kernel_cpu_100ns)
            $rows.Add($sample)
            Write-Host ('PAIRED_SAMPLE=' + ($sample | ConvertTo-Json -Compress))
        }
    }
}
function Median($values) {
    $sorted = @($values | Sort-Object)
    return $sorted[[int][math]::Floor($sorted.Count / 2)]
}
$summary = @()
foreach ($case in @($rows.case | Select-Object -Unique)) {
    $a = @($rows | Where-Object { $_.case -eq $case -and $_.version -eq 'baseline' })
    $b = @($rows | Where-Object { $_.case -eq $case -and $_.version -eq 'candidate' })
    if ($a.Count -ne 15 -or $b.Count -ne 15 -or @(@($a.outcome_digest)+@($b.outcome_digest) | Select-Object -Unique).Count -ne 1) { throw "Outcome parity or sample count failed: $case" }
    $delta = @()
    foreach ($i in 0..14) {
        $delta += [double]($b[$i].wall_ns - $a[$i].wall_ns) / $a[$i].wall_ns * 100.0
    }
    $entry = [ordered]@{case=$case; iterations=$a[0].iterations; parity=$true;
        baseline_wall_ns=(Median $a.wall_ns); candidate_wall_ns=(Median $b.wall_ns);
        paired_wall_change_percent=(Median $delta); paired_wall_percent_by_round=$delta; faster_pairs=@($delta | Where-Object { $_ -lt 0 }).Count;
        baseline_cpu_100ns=(Median $a.cpu_100ns); candidate_cpu_100ns=(Median $b.cpu_100ns);
        baseline_peak_ws_bytes=(Median $a.peak_working_set_bytes); candidate_peak_ws_bytes=(Median $b.peak_working_set_bytes);
        baseline_peak_commit_bytes=(Median $a.peak_commit_bytes); candidate_peak_commit_bytes=(Median $b.peak_commit_bytes)}
    $summary += $entry
    Write-Host ('PAIRED_SUMMARY=' + ($entry | ConvertTo-Json -Compress))
}
@{baseline=$baselineSha; candidate=$candidateSha; samples=$rows.ToArray(); summary=$summary} | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $root 'paired-native-boundary-perf.json') -Encoding utf8
