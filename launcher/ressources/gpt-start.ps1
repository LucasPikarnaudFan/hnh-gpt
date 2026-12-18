param([string]$Reglages = '')
$ErrorActionPreference = 'Stop'
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin

$gameFile = Join-Path $here 'game-dir.txt'
if (-not (Test-Path -LiteralPath $gameFile)) { throw "manque $gameFile" }
$gameDir = (Get-Content -LiteralPath $gameFile -TotalCount 1).Trim().TrimStart([char]0xFEFF)
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (-not (Test-Path -LiteralPath $title)) { throw "pas de jeu a $title" }
$exe = Join-Path $bin 'vodka.exe'
foreach ($f in @($exe, (Join-Path $bin 'D3D12\D3D12Core.dll'), (Join-Path $bin 'shader-replace'))) {
    if (-not (Test-Path -LiteralPath $f)) { throw "manque $f" }
}

Get-ChildItem env:LARP_* | ForEach-Object { Remove-Item -LiteralPath "env:$($_.Name)" }
$env:LARP_LOG = 'info'
$env:NO_COLOR = '1'
$env:LARP_GAME_DIR = $gameDir
$env:LARP_CACHE_DIR = Join-Path $here 'cache'
$env:LARP_DATA_DIR = Join-Path $here 'data'
$env:LARP_SHADER_REPLACE = Join-Path $bin 'shader-replace'
$env:LARP_DLSS_PATH = Join-Path $bin 'dlss'
$env:LARP_FSR_PATH = Join-Path $bin 'fsr'
$env:LARP_XESS_PATH = Join-Path $bin 'xess'
if (Test-Path -LiteralPath (Join-Path $bin 'streamline\sl.interposer.dll')) { $env:LARP_STREAMLINE_DIR = Join-Path $bin 'streamline' }
$env:LARP_RT = 'hardware'
$env:LARP_SUBRENDER_WORKERS = '8'
$env:LARP_LAZY_PIPELINES = '0'
$env:LARP_PERF_OVERLAY = '0'
$env:LARP_ULTRAWIDE = '0'
$ini = Join-Path $env:LARP_DATA_DIR '7952987A\settings.ini'
if (Test-Path -LiteralPath $ini) {
    $ligne = Get-Content -LiteralPath $ini | Where-Object { $_ -match '^\s*resolution\s*=\s*(\d{3,5}x\d{3,5})\s*$' } | Select-Object -First 1
    if ($ligne -and $ligne -match '(\d{3,5}x\d{3,5})') { $env:LARP_RESOLUTION = $Matches[1] }
}
$env:LARP_SUBMIT_AHEAD = '1'
$env:LARP_OPT_RELEASE_HELD = '1'
$env:LARP_OPT_VIEW_MIRROR = '1'
$env:LARP_HEAP_DIRECT = '1'
$env:LARP_OBJECT_DIRECT = '1'
$env:LARP_HNH_ENVOI_COUPE = '1'
$env:LARP_CARD_TIMES = 'echantillon:600'
$env:LARP_HNH_OS10 = '1'
$env:LARP_MINIDUMP = '1'
$env:LARP_HNH_LATENCE = '1'
$env:LARP_HNH_SONDE_CHARGEMENTS = '35'
$env:LARP_HNH_FLIP = '1'
$env:LARP_HNH_PLAFOND = '1'
$env:LARP_NO_TEARING = '1'
$env:LARP_HNH_DEUX_ETAGES = '1'
Write-Host 'reglages HNH : LARP_SUBMIT_AHEAD=1, LARP_OPT_RELEASE_HELD=1, LARP_OPT_VIEW_MIRROR=1, LARP_HEAP_DIRECT=1, LARP_OBJECT_DIRECT=1, LARP_HNH_ENVOI_COUPE=1, LARP_CARD_TIMES=echantillon:600, LARP_HNH_OS10=1, LARP_MINIDUMP=1, LARP_HNH_LATENCE=1, LARP_HNH_SONDE_CHARGEMENTS=35, LARP_HNH_FLIP=1, LARP_HNH_PLAFOND=1, LARP_NO_TEARING=1, LARP_HNH_DEUX_ETAGES=1'
foreach ($r in @($Reglages -split ',' | Where-Object { $_.Trim() })) {
    $k, $v = $r -split '=', 2
    if ($k.Trim() -notmatch '^LARP_[A-Z0-9_]+$' -or $null -eq $v) { throw "-Reglages : pas un reglage LARP_ : $r" }
    Set-Item -Path ('env:' + $k.Trim()) -Value $v.Trim()
    Write-Host ('reglage en plus : ' + $k.Trim() + ' = ' + $v.Trim())
}

$env:LARP_HITCH_MS='20'
$env:LARP_MEM_LOG='1'
$env:LARP_HNH_FPS_Y_PERCENT='12'
$offsetFile=Join-Path $here 'compteur.txt'
if(Test-Path -LiteralPath $offsetFile){
    $val=([IO.File]::ReadAllText($offsetFile)).Trim()
    if($val -match '^(?:[0-9]|[12][0-9]|3[0-5])$'){$env:LARP_HNH_FPS_Y_PERCENT=$val}
}
$logs = Join-Path $here 'logs'
New-Item -ItemType Directory -Force $env:LARP_CACHE_DIR, $env:LARP_DATA_DIR, $logs | Out-Null
$log = Join-Path $logs 'play.log'
Set-Location -LiteralPath $bin
$args_ = @('run', "`"$title`"", '--execute', '--console', 'series-x', '--', '-skipToIIS')
Write-Host ('HNH GPT 0.7.1 : ' + $exe)
Write-Host ('jeu : ' + $title + ', profil local')
if ($env:LARP_RESOLUTION) { Write-Host ('resolution : ' + $env:LARP_RESOLUTION + ' (ligne resolution de settings.ini)') }
Write-Host ('journal : ' + $log)

$hist = Join-Path $logs 'historique'
New-Item -ItemType Directory -Force -Path $hist | Out-Null
if (Test-Path -LiteralPath (Join-Path $logs 'session.ini')) {
    $id = (Get-Item -LiteralPath (Join-Path $logs 'session.ini')).LastWriteTime.ToString('yyyyMMdd-HHmmss')+'-'+[guid]::NewGuid().ToString('N').Substring(0,6)
    $d = Join-Path $hist $id
    New-Item -ItemType Directory -Path $d | Out-Null
    foreach($name in 'session.ini','bilan.ini','play.log','play.log.err','settings-depart.ini') {
        $from = Join-Path $logs $name
        if(Test-Path -LiteralPath $from){Move-Item -LiteralPath $from -Destination (Join-Path $d $name)}
    }
}
$mode='inconnu'
$fg='inconnu'
if (Test-Path -LiteralPath $ini) {
    Copy-Item -LiteralPath $ini -Destination (Join-Path $logs 'settings-depart.ini') -Force
    foreach($row in Get-Content -LiteralPath $ini) {
        if($row -match '^\s*upscaler_mode\s*=\s*(.+)$') {$mode=$Matches[1].Trim()}
        if($row -match '^\s*frame_generation\s*=\s*(.+)$') {$fg=$Matches[1].Trim()}
    }
}
$start=Get-Date
$maxWS=0L
$maxPrivate=0L
$sumWS=0.0
$n=0
$p = Start-Process -FilePath $exe -ArgumentList $args_ -NoNewWindow -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null=$p.Handle
while(-not $p.WaitForExit(2000)){
    try {
        $p.Refresh()
        $ws=$p.WorkingSet64
        $priv=$p.PrivateMemorySize64
        if($ws -gt 0){$maxWS=[Math]::Max($maxWS,$ws);$sumWS+=$ws;$n++}
        $maxPrivate=[Math]::Max($maxPrivate,$priv)
    } catch { }
}
$exitCode=$p.ExitCode
try {
    $inv=[Globalization.CultureInfo]::InvariantCulture
    $samples=@("code=$exitCode","date=$($start.ToString('dd/MM/yyyy HH:mm'))","image=$env:LARP_RESOLUTION / $mode","fg=FG $fg","samples=$n")
    if($n -gt 0){
        $samples+=@("ws_mean=$(($sumWS/$n/1MB).ToString('F3',$inv))","ws_max=$(($maxWS/1MB).ToString('F3',$inv))","private_max=$(($maxPrivate/1MB).ToString('F3',$inv))")
    }
    $samples | Set-Content -LiteralPath (Join-Path $logs 'session.ini') -Encoding UTF8
    if (Test-Path -LiteralPath "$log.err") {
        $errFile=[IO.File]::OpenRead("$log.err")
        try {
            $outFile=[IO.File]::Open($log,[IO.FileMode]::Append,[IO.FileAccess]::Write,[IO.FileShare]::Read)
            try {$outFile.WriteByte(10);$errFile.CopyTo($outFile)}
            finally {$outFile.Dispose()}
        } finally {$errFile.Dispose()}
        Remove-Item -LiteralPath "$log.err"
    }
    $python=Join-Path $env:LOCALAPPDATA 'Programs\Python\Launcher\py.exe'
    if(-not (Test-Path -LiteralPath $python)) { $python=Join-Path $env:SystemRoot 'py.exe' }
    if(Test-Path -LiteralPath $python){
        & $python -3 -I -B -X utf8 (Join-Path $here 'analyser.py') $logs
    }
} catch {Write-Warning ('Mesures indisponibles. '+$_.Exception.Message)}
Write-Host ('fin, code '+$exitCode)
exit $exitCode
