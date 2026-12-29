# Mide tiempo y memoria maxima de cada programa sobre los mismos archivos.
# Uso: medir.ps1 -Datos D:\IcleanBench\datos -Vueltas 5
param([string]$Datos='D:\IcleanBench\datos',[int]$Vueltas=5,[string]$Salida='D:\IcleanBench\resultados.json',[switch]$Frio)
$a='D:\IcleanBench\apps'
$progs=[ordered]@{
  'Iclean (Blood)'=@("$a\iclean\iclean.exe","duplicados $Datos")
  'Iclean anterior (Rust)'=@("$a\rust\iclean-rust.exe","duplicados $Datos")
  'fclones 0.35.0'=@("$a\fclones\fclones.exe","group $Datos --min 1")
  'Czkawka 12.0.2'=@("$a\czkawka\windows_czkawka_cli.exe","dup -d $Datos -m 1 -H")
}
function Invoke-Medida($exe,$arg){
  $i=New-Object Diagnostics.ProcessStartInfo $exe,$arg
  $i.UseShellExecute=$false;$i.RedirectStandardOutput=$true;$i.RedirectStandardError=$true
  $t=[Diagnostics.Stopwatch]::StartNew();$p=[Diagnostics.Process]::Start($i)
  $e=$p.StandardError.ReadToEndAsync();$o=$p.StandardOutput.ReadToEndAsync();$pico=0
  while(-not $p.WaitForExit(5)){ try{$p.Refresh();$pico=[math]::Max($pico,$p.PeakWorkingSet64)}catch{} }
  $t.Stop();[pscustomobject]@{ms=$t.Elapsed.TotalMilliseconds;mb=$pico/1MB;cpu=$p.TotalProcessorTime.TotalMilliseconds;cod=$p.ExitCode;txt=$o.Result+$e.Result}
}
# Abrir un archivo sin bufer hace que Windows lo saque de la memoria.
Add-Type @"
using System;using System.Runtime.InteropServices;using Microsoft.Win32.SafeHandles;
public class K{[DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]public static extern SafeFileHandle CreateFileW(string n,uint a,uint s,IntPtr p,uint c,uint f,IntPtr t);}
"@
function Clear-Cache { foreach($f in Get-ChildItem $Datos -Recurse -File){ $h=[K]::CreateFileW($f.FullName,2147483648,7,[IntPtr]0,3,0x20000000,[IntPtr]0); if($h.IsInvalid){throw "no se pudo vaciar $($f.FullName)"}; $h.Dispose() } }
# Lee todo una vez para que todos partan con los archivos ya en memoria.
if(-not $Frio){ Get-ChildItem $Datos -Recurse -File | ForEach-Object { [void][IO.File]::ReadAllBytes($_.FullName) } }
$m=@{}; foreach($n in $progs.Keys){$m[$n]=@()}
# Se turnan, asi una molestia pasajera de la PC no castiga a uno solo.
for($v=0;$v -lt $Vueltas;$v++){ foreach($n in $progs.Keys){ if(Test-Path $progs[$n][0]){ if($Frio){Clear-Cache}; $m[$n]+=Invoke-Medida $progs[$n][0] $progs[$n][1] } } }
$r=foreach($n in $progs.Keys){ if($m[$n].Count){ $s=$m[$n].ms|Sort-Object; $h=[int][math]::Floor($s.Count/2)
  [pscustomobject]@{programa=$n;ms=[math]::Round($s[$h]);min=[math]::Round($s[0]);max=[math]::Round($s[-1]);cpu=[math]::Round(($m[$n].cpu|Sort-Object)[$h]);ram_mb=[math]::Round(($m[$n].mb|Measure-Object -Maximum).Maximum,1);exe_mb=[math]::Round((Get-Item $progs[$n][0]).Length/1MB,2);cod=$m[$n][-1].cod} } }
$r | Format-Table -AutoSize; ConvertTo-Json @($r) | Out-File $Salida -Encoding utf8


