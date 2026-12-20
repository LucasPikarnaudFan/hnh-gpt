# SPDX-License-Identifier: GPL-3.0-or-later
# Build the Windows session helper only. Nothing is installed or launched.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Microsoft Visual Studio\2022'
$framework = Join-Path ([Environment]::GetFolderPath('Windows')) 'Microsoft.NET\Framework64\v4.0.30319'
$compiler = $null
foreach ($edition in @('Community','Professional','Enterprise','BuildTools')) {
    $bin = Join-Path $root ($edition+'\MSBuild\Current\Bin\Roslyn\csc.exe')
    if (Test-Path -LiteralPath $bin -PathType Leaf) { $compiler=$bin; break }
}
if (-not $compiler) { throw 'MSBuild / Roslyn for Visual Studio 2022 x64 required.' }
$release = (Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\NET Framework Setup\NDP\v4\Full' -Name Release).Release
if ($release -lt 528040) { throw '.NET Framework 4.8 required.' }
Push-Location -LiteralPath $PSScriptRoot
$oldTemp = $env:TEMP
$oldTmp = $env:TMP
try {
    $env:TEMP=$PSScriptRoot
    $env:TMP=$PSScriptRoot
    if (Test-Path -LiteralPath '.\SessionDuo.exe') {
        $item = Get-Item -LiteralPath '.\SessionDuo.exe'
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected link.' }
    }
    & $compiler /noconfig /nostdlib+ /nologo /target:winexe /platform:x64 /optimize+ /debug- /deterministic+ /warnaserror+ /langversion:7.3 "/reference:$framework\mscorlib.dll" "/reference:$framework\System.dll" /out:SessionDuo.exe SessionDuo.cs
    if ($LASTEXITCODE -ne 0) { throw 'Compilation failed.' }
    (Get-FileHash -LiteralPath '.\SessionDuo.exe' -Algorithm SHA256).Hash
} finally {
    $env:TMP=$oldTmp
    $env:TEMP=$oldTemp
    Pop-Location
}
