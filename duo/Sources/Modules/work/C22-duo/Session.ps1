# SPDX-License-Identifier: GPL-3.0-or-later
# Private child of the local test tool. No software or system configuration changes.
$ErrorActionPreference='Stop'
if(!$env:C22_RUN_EXE -or !$env:C22_RUN_TITLE -or !$env:C22_DUO_INSTANCE -or $env:C22_DUO_LOCAL -notmatch '^[01]$'){exit 42}
if($env:C22_DUO_DIR -ne (Get-Location).Path -or $env:LARP_DATA_DIR -ne (Join-Path $env:C22_DUO_DIR 'data') -or $env:LARP_CACHE_DIR -ne (Join-Path $env:C22_DUO_DIR 'cache') -or $env:VICTORY_SCRIPTHOOK_DIR -ne (Join-Path $env:C22_DUO_DIR 'runtime')){exit 42}
if((Split-Path -Leaf $env:C22_RUN_EXE) -ne 'larp-coop.exe' -or (Split-Path -Leaf $env:C22_RUN_TITLE) -ne 'game_scarlett_master.exe'){exit 42}
$created=$false
$guard=[System.Threading.Mutex]::new($true,'HNH-GPT-session',[ref]$created)
try {
    if(!$created -or (Get-Process -Name 'vodka*','larp*','game_scarlett*' -ErrorAction SilentlyContinue)){exit 41}
    $psi=[System.Diagnostics.ProcessStartInfo]::new()
    $psi.FileName=$env:C22_RUN_EXE
    $psi.WorkingDirectory=$env:C22_DUO_DIR
    $psi.Arguments='run "'+$env:C22_RUN_TITLE+'" --execute -- -skipToIIS'
    $psi.UseShellExecute=$false
    $psi.CreateNoWindow=$true
    $psi.EnvironmentVariables.Remove('C22_RUN_TITLE')
    $psi.EnvironmentVariables.Remove('C22_RUN_EXE')
    $app=[System.Diagnostics.Process]::Start($psi)
    $app.WaitForExit()
    exit $app.ExitCode
} finally {
    if($created){$guard.ReleaseMutex()}
    $guard.Dispose()
}
