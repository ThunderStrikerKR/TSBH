$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = (Resolve-Path '.').Path
$baseline = Join-Path $root 'baseline'
$candidate = Join-Path $root 'candidate'
$shipping = Join-Path $root 'shipping'
$harness = Join-Path $root 'harness/scripts/paired-native-boundary-perf.rs'
$baselineSha = (& git -C $baseline rev-parse HEAD).Trim()
$candidateSha = (& git -C $candidate rev-parse HEAD).Trim()
$shippingSha = (& git -C $shipping rev-parse HEAD).Trim()
if ($baselineSha -ne $env:BANDO_PAIRED_HEAD -or $candidateSha -ne $baselineSha -or $shippingSha -ne $baselineSha) { throw 'Unexpected comparison source' }
Write-Host "PAIRED_SOURCE current=$baselineSha acl_variant=$candidateSha shipping_variant=$shippingSha"
# Only disposable checkouts are modified. Each variant changes exactly one
# production decision; no alternate authority or skipped security setter.
function Replace-Exact($text,$old,$new) {
    if ([regex]::Matches($text,[regex]::Escape($old)).Count -ne 1) { throw "Unexpected selective comparison anchor: $($old.Substring(0,[Math]::Min(120,$old.Length)))" }
    return $text.Replace($old,$new)
}
$aclPath = Join-Path $candidate 'egui-app/src/private_storage.rs'
$aclText = [IO.File]::ReadAllText($aclPath).Replace("`r`n","`n")
$start = $aclText.IndexOf('        // No cached authorization: read the current descriptor every time.')
$end = $aclText.IndexOf('        if SetFileSecurityW(name.as_ptr()', $start)
if ($start -lt 0 -or $end -le $start) { throw 'ACL comparison block missing' }
$block = $aclText.Substring($start,$end-$start)
if (!$block.Contains('if matches_current{return Ok(false)}')) { throw 'ACL comparison boundary mismatch' }
$aclText = Replace-Exact $aclText $block ''
$aclText = Replace-Exact $aclText "            GetFileSecurityW,GetSecurityDescriptorControl,GetSecurityDescriptorDacl,GetAce,`n            IsValidAcl,ACL,ACE_HEADER,SE_DACL_PROTECTED,`n" ''
[IO.File]::WriteAllText($aclPath,$aclText,[Text.UTF8Encoding]::new($false))
# Shipping variant restores the exact former redundant version query, without
# changing the guarded connection or transaction and without ACL changes.
$shippingPath = Join-Path $shipping 'egui-app/src/gateway.rs'
$shippingText = [IO.File]::ReadAllText($shippingPath).Replace("`r`n","`n")
$anchor = '        let committed=bando_data_access::update_v2_entity_if_changed(&mut conn,true,|before|{'
$methodStart = $shippingText.IndexOf('    fn mutate_shipping(&self,revision:u64,action:&str,data:Value)')
$methodEnd = $shippingText.IndexOf($anchor,$methodStart)
if ($methodStart -lt 0 -or $methodEnd -le $methodStart) { throw 'Shipping comparison anchor missing' }
$prefix = $shippingText.Substring($methodStart,$methodEnd-$methodStart)
if (!$prefix.Contains('open_bound_business_connection(OpenFlags::SQLITE_OPEN_READ_WRITE)?;') -or $prefix.Contains('SELECT version FROM core_schema')) { throw 'Unexpected shipping implementation' }
$restore = @'
        let version:i64=conn.query_row(
            "SELECT version FROM core_schema WHERE key='business-core'",
            [],|row|row.get(0),
        ).map_err(|_|"운영 DB 스키마를 확인할 수 없습니다.".to_owned())?;
        if !bando_data_access::supported_relational_version(version){return Err("지원하지 않는 운영 DB 버전입니다.".into());}
'@
$shippingText = $shippingText.Insert($methodEnd,$restore+"`n")
[IO.File]::WriteAllText($shippingPath,$shippingText,[Text.UTF8Encoding]::new($false))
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
foreach ($version in @('baseline','candidate','shipping')) {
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
    # No-op rewrite count is intentionally different in the always-set ACL
    # variant; the actual protected ACL and invalid-sidecar gates must pass.
    foreach ($securityTest in @('private_storage::tests::windows_dacl_is_protected_with_only_two_access_entries','private_storage::tests::protects_existing_bytes_without_rewriting_or_deleting','private_storage::tests::rejects_non_file_sidecar_and_relative_directory')) {
        $securityOutput = @(Run-TestProcess $dest @($securityTest,'--exact','--nocapture','--test-threads=1') "$version-$($securityTest.Split(':')[-1])")
        if (-not ($securityOutput | Where-Object { $_ -match 'test result: ok\. 1 passed; 0 failed; 0 ignored;' })) { throw "Security gate did not execute: $version $securityTest" }
    }
}
$rows = [System.Collections.Generic.List[object]]::new()
foreach ($case in @('P01_acl','P01_preview','P04_shipping')) {
    $env:BANDO_PAIRED_CASE = $case
    $variant = if ($case -eq 'P04_shipping') { 'shipping' } else { 'candidate' }
    for ($round=0; $round -lt 15; $round++) {
        # Alternate the order in the same runner to reduce drift; fresh process
        # and independently seeded isolated fixtures for every sample.
        $order = if ($round % 2 -eq 0) { @('baseline',$variant) } else { @($variant,'baseline') }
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
    $variant = if ($case -eq 'P04_shipping') { 'shipping' } else { 'candidate' }
    $b = @($rows | Where-Object { $_.case -eq $case -and $_.version -eq $variant })
    if ($a.Count -ne 15 -or $b.Count -ne 15 -or @(@($a.outcome_digest)+@($b.outcome_digest) | Select-Object -Unique).Count -ne 1) { throw "Outcome parity or sample count failed: $case" }
    $delta = @()
    foreach ($i in 0..14) {
        $delta += [double]($b[$i].wall_ns - $a[$i].wall_ns) / $a[$i].wall_ns * 100.0
    }
    $entry = [ordered]@{case=$case; variant=$variant; iterations=$a[0].iterations; parity=$true;
        baseline_wall_ns=(Median $a.wall_ns); candidate_wall_ns=(Median $b.wall_ns);
        paired_wall_change_percent=(Median $delta); paired_wall_percent_by_round=$delta; faster_pairs=@($delta | Where-Object { $_ -lt 0 }).Count;
        baseline_cpu_100ns=(Median $a.cpu_100ns); candidate_cpu_100ns=(Median $b.cpu_100ns);
        baseline_peak_ws_bytes=(Median $a.peak_working_set_bytes); candidate_peak_ws_bytes=(Median $b.peak_working_set_bytes);
        baseline_peak_commit_bytes=(Median $a.peak_commit_bytes); candidate_peak_commit_bytes=(Median $b.peak_commit_bytes)}
    $summary += $entry
    Write-Host ('PAIRED_SUMMARY=' + ($entry | ConvertTo-Json -Compress))
}
@{baseline=$baselineSha; candidate=$candidateSha; shipping=$shippingSha; comparison='current_vs_single_reversion'; samples=$rows.ToArray(); summary=$summary} | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $root 'paired-native-boundary-perf.json') -Encoding utf8
