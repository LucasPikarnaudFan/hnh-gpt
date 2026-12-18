$ErrorActionPreference='Stop'
$lab=Join-Path $PSScriptRoot ([Guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $lab
$root=Join-Path $lab 'simulation'
$null=New-Item -ItemType Directory -Path $root
$origin=Join-Path $lab 'hors-ligne'
$null=New-Item -ItemType Directory -Path $origin
$csc=(Get-ChildItem 'C:\Program Files\Microsoft Visual Studio\2022\*\MSBuild\Current\Bin\Roslyn\csc.exe'|Select-Object -First 1).FullName
if(!$csc){throw "Compilation indisponible"}
$utf8=[Text.UTF8Encoding]::new($false)
$key=[Security.Cryptography.RSACryptoServiceProvider]::new(2048)
$key.PersistKeyInCsp=$false
$pub=Join-Path $lab 'test.xml'
[IO.File]::WriteAllText($pub,$key.ToXmlString($false),$utf8)
$s=[IO.File]::ReadAllText((Join-Path $PSScriptRoot '..\src\GptUpdate.cs'))
function Replace-Block([string]$t,[string]$start,[string]$end,[string]$code){
   $a=$t.IndexOf($start);$b=$t.IndexOf($end,$a)
   if($a -lt 0 -or $b -le $a){throw "Base inconnue"}
   return $t.Substring(0,$a)+$code+[Environment]::NewLine+$t.Substring($b)
}
$s=Replace-Block $s 'static readonly string Root =' 'static readonly string Installed' ('static readonly string Root = @"'+$root+'";')
$stub=@'
static bool Playing() { return File.Exists(Path.Combine(Root, "game")); }
static string LatestTag(){ return File.ReadAllText(Path.Combine(Path.GetDirectoryName(Root),"hors-ligne","tag")); }
static void Download(string cwd,string tag,bool signatureOnly) {
    string remote=Path.Combine(Path.GetDirectoryName(Root),"hors-ligne");
    if(tag!="v1.7.3")throw new IOException();
    if(!signatureOnly) File.Copy(Path.Combine(remote,Asset),Path.Combine(cwd,Asset));
    File.Copy(Path.Combine(remote,Asset+".sig"),Path.Combine(cwd,Asset+".sig"));
}
'@
$s=Replace-Block $s 'static bool Playing()' 'static string NewJob()' $stub
if($s.Contains('gh.exe') -or $s.Contains('HNH-GPT-local') -or $s.Contains('C:\GTA6-PC')){ throw 'Simulation non isolee' }
$s+=@'
class Simulation {
   public static void Main(string[] args) {
       if (Hnh.GptUpdate.RunHelper(args)) return;
       string root=AppDomain.CurrentDomain.BaseDirectory;
       string result;
       switch(args[0]){
       case "rollback": result=Hnh.GptUpdate.Rollback(root).ToString();break;
       case "bad-root": result=Hnh.GptUpdate.Check(System.IO.Path.GetDirectoryName(root)+"-autre",true);break;
       case "version": result=Hnh.GptUpdate.Verified(typeof(Simulation).Assembly.Location, typeof(Simulation).Assembly.Location+".sig").ToString();break;
       default: result=Hnh.GptUpdate.Check(root,args[0]!="preview");break;
       }
       System.IO.File.WriteAllText(System.IO.Path.Combine(root,"result"), result);
       if(args[0]=="tamper"){
           string dir=System.IO.Path.Combine(root,".hnh-gpt-update");
           string id=System.IO.File.ReadAllText(System.IO.Path.Combine(dir,"attente.txt"));
           System.IO.File.AppendAllText(System.IO.Path.Combine(dir,id,"HNH-GPT-Launcher.exe"),"xxx");
       }
   }
}
'@
$exe=Join-Path $root 'HNH GPT Launcher.exe'
$candidate=Join-Path $origin 'HNH-GPT-Launcher.exe'
$tag=Join-Path $origin 'tag'
foreach($v in 2,3) {
    $src=Join-Path $lab "test$v.cs"
    [IO.File]::WriteAllText($src,$s.Replace('namespace Hnh',('[assembly: System.Reflection.AssemblyVersion("1.7.'+$v+'.0")]'+[Environment]::NewLine+'namespace Hnh')),$utf8)
    $out=if($v -eq 2){$exe}else{$candidate}
    & $csc /nologo /target:winexe /langversion:7.3 /platform:x64 /codepage:65001 "/resource:$pub,gpt-public.xml" "/out:$out" $src
    if($LASTEXITCODE -ne 0){throw 'Compilation'}
    [IO.File]::WriteAllBytes(($out+'.sig'),$key.SignData([IO.File]::ReadAllBytes($out),[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1))
}
$key.Dispose()
$result=Join-Path $root result
$script:n=0
function Test-Action([string]$action,[string]$mot){
    $proc=Start-Process -FilePath $exe -ArgumentList $action -WorkingDirectory $root -WindowStyle Hidden -PassThru
    if(!$proc.WaitForExit(10000) -or $proc.ExitCode -ne 0){throw "Erreur $action"}
    $str=[IO.File]::ReadAllText($result)
    if(!$str.Contains($mot)){throw "$action - attendu $mot, recu $str"}
    $script:n++; Write-Output "$action $str"
}
function Wait-Change([int]$v){
    for($i=0;$i -lt 100;$i++){
        if([Diagnostics.FileVersionInfo]::GetVersionInfo($exe).FileBuildPart -eq $v){return}
        Start-Sleep -Milliseconds 100
    }
    throw "Version $v manquante"
}
Test-Action 'bad-root' 'hors du dossier'
Test-Action 'version' '1.7.2.0'
foreach($bad in 'v1.7.1','v01.7.3','1.7.3','v1.7.3-rc','v1.7.3/../../','v1.7.3.0') {
    [IO.File]::WriteAllText($tag,$bad)
    Test-Action check 'non reconnue'
}
[IO.File]::WriteAllText($tag,'v1.7.2')
Test-Action check 'est'
[IO.File]::WriteAllText($tag,'v1.7.3')
Test-Action preview 'disponible'
$bytes=[IO.File]::ReadAllBytes($candidate)
$sig=[IO.File]::ReadAllBytes($candidate+'.sig')
[IO.File]::AppendAllText($candidate,"BAD")
Test-Action check 'non valide'
[IO.File]::WriteAllBytes($candidate,[IO.File]::ReadAllBytes($exe))
[IO.File]::WriteAllBytes(($candidate+'.sig'),[IO.File]::ReadAllBytes($exe+'.sig'))
Test-Action check 'non valide'
[IO.File]::WriteAllBytes($candidate,$bytes)
[IO.File]::WriteAllBytes(($candidate+'.sig'),$sig)
Test-Action tamper 'Installation'
Start-Sleep -Milliseconds 1000
Test-Action version '1.7.2.0'
Test-Action check 'Installation'
Wait-Change 3
Test-Action version '1.7.3.0'
$game=Join-Path $root 'game'
[IO.File]::WriteAllText($game,'test')
Test-Action rollback 'False'
Remove-Item -LiteralPath $game
Test-Action rollback 'True'
Wait-Change 2
Test-Action version '1.7.2.0'
Test-Action check 'après ton retour'
Test-Action rollback 'False'
"OK $script:n tests. Simulation dans $lab"
