param([string]$Exe="$PSScriptRoot/../target/release/EventHorizon.exe",[switch]$Visible)
$ErrorActionPreference='Stop'
if(Get-Process EventHorizon -ErrorAction SilentlyContinue){throw 'Chiudi prima Event Horizon'}
$mode=if($Visible){'--bench-visible'}else{'--benchmark'}
$p=Start-Process -FilePath $Exe -WindowStyle Hidden -ArgumentList $mode -PassThru
Start-Sleep 2
$p.Refresh()
$start=$p.TotalProcessorTime.TotalSeconds
$watch=[Diagnostics.Stopwatch]::StartNew()
$h0=$p.HandleCount
Start-Sleep 10
$p.Refresh()
[pscustomobject]@{Mode=$mode;CPUpercent=100*($p.TotalProcessorTime.TotalSeconds-$start)/$watch.Elapsed.TotalSeconds/[Environment]::ProcessorCount;WorkingMiB=$p.WorkingSet64/1MB;PrivateMiB=$p.PrivateMemorySize64/1MB;Threads=$p.Threads.Count;HandlesBefore=$h0;Handles=$p.HandleCount}
if(!$p.WaitForExit(8000) -or $p.ExitCode){throw 'Benchmark incompleto'}
Get-Content (Join-Path (Split-Path $Exe) 'horizon.log') -Tail 6
