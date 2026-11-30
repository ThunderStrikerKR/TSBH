param([switch]$Isolate)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = (Resolve-Path '.').Path
$baseline = Join-Path $root 'baseline'
$candidate = Join-Path $root 'candidate'
$harness = Join-Path $candidate 'scripts/paired-native-boundary-perf.rs'
$baselineSha = (& git -C $baseline rev-parse HEAD).Trim()
$candidateSha = (& git -C $candidate rev-parse HEAD).Trim()
if ($baselineSha -ne '04c9a8e61b1fc2ef64fcd63cb628a9b14a868dcd') { throw 'Unexpected baseline' }
if ($candidateSha -ne $env:BANDO_PAIRED_HEAD) { throw 'Unexpected candidate' }
if ($Isolate) { $baselineSha = $candidateSha; $rounds = 15; $cases = @('P01_preview','P04_shipping'); $versions = @('candidate') }
else { $rounds = 7; $cases = @('P01_acl','P01_preview','P02_path','P03_reply_open','P04_read','P04_shipping'); $versions = @('baseline','candidate') }
Write-Host "PAIRED_SOURCE baseline=$baselineSha candidate=$candidateSha isolation=$Isolate"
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
# Applied only to the disposable candidate checkout for a same-binary A/B
# experiment. Never edit the repository or alter production authorization.
function Replace-Exact($text, $old, $new, $label) {
    # PowerShell here-string line endings follow the Windows checkout.
    $old = $old.Replace("`r`n","`n")
    $new = $new.Replace("`r`n","`n")
    $count = [regex]::Matches($text, [regex]::Escape($old)).Count
    if ($count -ne 1) { throw "Expected exactly one source anchor: $label ($count)" }
    return $text.Replace($old, $new)
}
function Prepare-IsolatedVariants($checkout) {
    $preview = Join-Path $checkout 'egui-app/src/preview_store.rs'
    $p = [IO.File]::ReadAllText($preview).Replace("`r`n","`n")
    $p = Replace-Exact $p @'
    fn initialize_in(directory:PathBuf) -> Result<Self,String>{
'@ @'
    fn initialize_in(directory:PathBuf) -> Result<Self,String>{
        Self::initialize_open(directory).map(|(store,_)|store)
    }

    fn initialize_open(directory:PathBuf) -> Result<(Self,Connection),String>{
'@ 'preview initializer'
    $p = Replace-Exact $p @'
        let columns = stmt.query_map([], |row| row.get::<_, String>(1))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        if !columns.iter().any(|name| name == "order_type") {
'@ @'
        let columns = stmt.query_map([], |row| row.get::<_, String>(1))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        drop(stmt);
        if !columns.iter().any(|name| name == "order_type") {
'@ 'release schema statement before moving connection'
    $p = Replace-Exact $p @'
        crate::private_storage::protect_sqlite_files(&store.path)?;
        Ok(store)
    }
'@ @'
        crate::private_storage::protect_sqlite_files(&store.path)?;
        Ok((store,conn))
    }

    #[cfg(test)]
    pub(crate) fn paired_load_initialized_source()->Result<WorkingSource,String>{
        let (_,conn)=Self::initialize_open(Self::directory()?)?;
        Self::load_source_using(||Ok(conn))
    }

    #[cfg(test)]
    pub(crate) fn paired_save_initialized_source(source:&WorkingSource)->Result<u64,String>{
        let (_,conn)=Self::initialize_open(Self::directory()?)?;
        Self::save_source_using(source,||Ok(conn))
    }
'@ 'same initialized handle'
    $p = Replace-Exact $p @'
    pub fn load_source(&self) -> Result<WorkingSource, String> {
        let conn = self.open_connection()?;
'@ @'
    pub fn load_source(&self) -> Result<WorkingSource, String> {
        Self::load_source_using(||self.open_connection())
    }

    fn load_source_using(open:impl FnOnce()->Result<Connection,String>)->Result<WorkingSource,String>{
        let conn = open()?;
'@ 'load source existing body'
    $p = Replace-Exact $p @'
    pub fn save_source(&self, source: &WorkingSource) -> Result<u64, String> {
        validate_source(source)?;
'@ @'
    pub fn save_source(&self, source: &WorkingSource) -> Result<u64, String> {
        Self::save_source_using(source,||self.open_connection())
    }

    fn save_source_using(source:&WorkingSource,open:impl FnOnce()->Result<Connection,String>)->Result<u64,String>{
        validate_source(source)?;
'@ 'save source existing body'
    $p = Replace-Exact $p @'
        let encoded = payload.to_string();
        let mut conn = self.open_connection()?;
'@ @'
        let encoded = payload.to_string();
        let mut conn = open()?;
'@ 'save source connection'
    [IO.File]::WriteAllText($preview,$p,[Text.UTF8Encoding]::new($false))
    $gateway = Join-Path $checkout 'egui-app/src/gateway.rs'
    $g = [IO.File]::ReadAllText($gateway).Replace("`r`n","`n")
    $g = Replace-Exact $g @'
        PreviewStore::initialize()?.load_source()
'@ @'
        #[cfg(test)]
        if std::env::var("BANDO_PAIRED_ISOLATION_VARIANT").as_deref()==Ok("candidate"){
            return PreviewStore::paired_load_initialized_source();
        }
        PreviewStore::initialize()?.load_source()
'@ 'gateway preview load'
    $g = Replace-Exact $g @'
        PreviewStore::initialize()?.save_source(source)
'@ @'
        #[cfg(test)]
        if std::env::var("BANDO_PAIRED_ISOLATION_VARIANT").as_deref()==Ok("candidate"){
            return PreviewStore::paired_save_initialized_source(source);
        }
        PreviewStore::initialize()?.save_source(source)
'@ 'gateway preview save'
    $g = Replace-Exact $g @'
        // The guarded connection has already verified the required v2 schema.
        let committed=bando_data_access::update_v2_entity_if_changed(&mut conn,true,|before|{
'@ @'
        // The guarded connection has already verified the required v2 schema.
        #[cfg(test)]
        if std::env::var("BANDO_PAIRED_ISOLATION_VARIANT").as_deref()==Ok("baseline"){
            let version:i64=conn.query_row(
                "SELECT version FROM core_schema WHERE key='business-core'",
                [],|row|row.get(0),
            ).map_err(|_|"운영 DB 스키마를 확인할 수 없습니다.".to_owned())?;
            if !bando_data_access::supported_relational_version(version){return Err("지원하지 않는 운영 DB 버전입니다.".into());}
        }
        let committed=bando_data_access::update_v2_entity_if_changed(&mut conn,true,|before|{
'@ 'restore original shipping query for baseline only'
    [IO.File]::WriteAllText($gateway,$g,[Text.UTF8Encoding]::new($false))
    Write-Host 'ISOLATION: test-only variants prepared; schema migrations, CAS, ACL and shipping rules preserved'
}

foreach ($version in $versions) {
    $checkout = Join-Path $root $version
    if ($Isolate) { Prepare-IsolatedVariants $checkout }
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
if ($Isolate) { $bins['baseline'] = $bins['candidate'] }
$rows = [System.Collections.Generic.List[object]]::new()
foreach ($case in $cases) {
    $env:BANDO_PAIRED_CASE = $case
    for ($round=0; $round -lt $rounds; $round++) {
        # Alternate the order in the same runner to reduce drift; fresh process
        # and independently seeded isolated fixtures for every sample.
        $order = if ($round % 2 -eq 0) { @('baseline','candidate') } else { @('candidate','baseline') }
        foreach ($version in $order) {
            if ($Isolate) { $env:BANDO_PAIRED_ISOLATION_VARIANT = $version }
            else { Remove-Item Env:BANDO_PAIRED_ISOLATION_VARIANT -ErrorAction SilentlyContinue }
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
    if ($a.Count -ne $rounds -or $b.Count -ne $rounds -or @(@($a.outcome_digest)+@($b.outcome_digest) | Select-Object -Unique).Count -ne 1) { throw "Outcome parity or sample count failed: $case" }
    $delta = @()
    foreach ($i in 0..($rounds-1)) {
        $delta += [double]($b[$i].wall_ns - $a[$i].wall_ns) / $a[$i].wall_ns * 100.0
    }
    $entry = [ordered]@{case=$case; iterations=$a[0].iterations; parity=$true;
        baseline_wall_ns=(Median $a.wall_ns); candidate_wall_ns=(Median $b.wall_ns);
        paired_wall_change_percent=(Median $delta);
        baseline_cpu_100ns=(Median $a.cpu_100ns); candidate_cpu_100ns=(Median $b.cpu_100ns);
        baseline_peak_ws_bytes=(Median $a.peak_working_set_bytes); candidate_peak_ws_bytes=(Median $b.peak_working_set_bytes);
        baseline_peak_commit_bytes=(Median $a.peak_commit_bytes); candidate_peak_commit_bytes=(Median $b.peak_commit_bytes)}
    $summary += $entry
    Write-Host ('PAIRED_SUMMARY=' + ($entry | ConvertTo-Json -Compress))
}
@{baseline=$baselineSha; candidate=$candidateSha; isolation=[bool]$Isolate; samples=$rows.ToArray(); summary=$summary} | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $root 'paired-native-boundary-perf.json') -Encoding utf8
