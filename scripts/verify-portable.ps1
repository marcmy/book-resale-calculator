param([Parameter(Mandatory=$true)][string]$Path)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $Path).Path
$vswhere = Join-Path (Get-Item 'Env:ProgramFiles(x86)').Value 'Microsoft Visual Studio\Installer\vswhere.exe'
$dumpbin = & $vswhere -latest -products '*' -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' | Select-Object -First 1
if (-not $dumpbin -or -not (Test-Path $dumpbin)) { throw 'MSVC dumpbin not found.' }
$imports = & $dumpbin /dependents $exe | Out-String
if ($LASTEXITCODE -ne 0) { throw 'Could not inspect executable imports.' }
if ($imports -match '(?im)^\s*(vcruntime|msvcp|msvcr|concrt|ucrtbase|api-ms-win-crt-|node|libgcc|libstdc\+\+|libwinpthread)[^\s]*\.dll\s*$') {
    throw "Unexpected external runtime dependency: $($Matches[0])"
}
$headers = & $dumpbin /headers $exe | Out-String
if ($LASTEXITCODE -ne 0 -or $headers -notmatch '8664 machine \(x64\)' -or $headers -notmatch 'subsystem \(Windows GUI\)') {
    throw 'Expected an x64 Windows GUI executable.'
}
foreach ($flag in 'Dynamic base','NX compatible','High Entropy Virtual Addresses') {
    if ($headers -notmatch [regex]::Escape($flag)) { throw "Missing PE mitigation: $flag" }
}
Write-Host $imports
Write-Host 'Portable x64 GUI executable passed import and mitigation checks.'
