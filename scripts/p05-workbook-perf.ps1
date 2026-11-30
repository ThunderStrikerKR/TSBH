$ErrorActionPreference = 'Stop'
$root = (Resolve-Path '.').Path
$source = Join-Path $root 'egui-app/src/native_workbooks.rs'
$variant = Join-Path $root 'egui-app/src/p05_native_workbooks_candidate.rs'
$test = Join-Path $root 'egui-app/tests/p05_workbook_perf.rs'
if ((& git rev-parse HEAD).Trim() -ne $env:BANDO_P05_HEAD) { throw 'Unexpected source revision' }
if ((Test-Path $variant) -or (Test-Path $test)) { throw 'Benchmark temporary files already exist' }
function Replace-Exact($text,$old,$new) {
    $old = $old.Replace("`r`n","`n")
    $new = $new.Replace("`r`n","`n")
    if ([regex]::Matches($text,[regex]::Escape($old)).Count -ne 1) { throw 'Unexpected workbook source anchor' }
    return $text.Replace($old,$new)
}
$p = [IO.File]::ReadAllText($source).Replace("`r`n","`n")
$p = Replace-Exact $p @'
        let aggregate_values:Vec<String>=(0..17).map(value).collect();
        row["aggregateValues"]=json!(aggregate_values);
'@ @'
        row["aggregateValues"]=json!(aggregate_values);
'@
$p = Replace-Exact $p @'
        let mut row=json!({"row":r+1,"name":value(0),"goods":value(8),
            "address":value(2),"phone":value(3),"mobile":value(4),
            "rawFreight":value(6),"tracking":value(16),
'@ @'
        let aggregate_values:Vec<String>=(0..17).map(value).collect();
        let mut row=json!({"row":r+1,"name":&aggregate_values[0],"goods":&aggregate_values[8],
            "address":&aggregate_values[2],"phone":&aggregate_values[3],"mobile":&aggregate_values[4],
            "rawFreight":&aggregate_values[6],"tracking":&aggregate_values[16],
'@
try {
    [IO.File]::WriteAllText($variant,$p,[Text.UTF8Encoding]::new($false))
    Copy-Item -LiteralPath (Join-Path $root 'scripts/p05-workbook-perf.rs') -Destination $test
    Write-Host "P05_SOURCE=$env:BANDO_P05_HEAD"
    & cargo test --locked --release --no-default-features --manifest-path egui-app/Cargo.toml --test p05_workbook_perf compare_factory_row_text_reuse -- --exact --nocapture --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "P05 benchmark failed: $LASTEXITCODE" }
} finally {
    Remove-Item -LiteralPath $variant,$test -ErrorAction SilentlyContinue
}
