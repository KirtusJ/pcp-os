param([string]$Rustc="rustc.exe",[switch]$Serial)
$ErrorActionPreference="Stop"
Push-Location $PSScriptRoot
try {
    $scratch=Join-Path $PSScriptRoot ("build\meter-"+[guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $scratch | Out-Null
    Copy-Item src,data -Recurse -Destination $scratch
    Copy-Item Build-Windows.ps1 -Destination $scratch
    $hostfile=Join-Path $scratch "src\windows.rs"
    $encoding=[Text.UTF8Encoding]::new($false)
    $code=[IO.File]::ReadAllText($hostfile)
    $a=$code.IndexOf('pub extern "system" fn sol_main()')
    $b=$code.IndexOf('#[link(name = "kernel32"', $a)
    if($a -lt 0 -or $b -lt 0){throw "Cannot locate the metering point"}
    $measure=@"
pub extern "system" fn sol_main()->!{ unsafe {
    art::boot();
    if game::selftest()!=0 { ExitProcess(86) }
    let mut m=game::motor::Motor::start();
    game::plate(1);
    compose(&mut m);
    let mut freq=0;
    QueryPerformanceFrequency(&mut freq);
    let mut times=[0u32;257+84];
    let mut count=0;
    let mut tick=0;
    for &(k,n) in game::lap_keys(){
        for i in 0..n{
            tick+=1;
            if (tick*257)/1367==count {
                game::step(k,if i==0{k}else{0});
                continue;
            }
            let s=clock();
            game::step(k,if i==0{k}else{0});compose(&mut m);
            times[count]=((clock()-s)*1_000_000/freq)as u32;
            count+=1;
        }
    }
    if tick!=1367 || count!=257 {ExitProcess(89);}
    if game::telemetry()!=[1,0,0,0] {ExitProcess(87);}
    for sample in [7usize,11,12,14,17,18,19]{
        game::plate(sample);
        for _ in 0..12{
            let s=clock();compose(&mut m);
            times[count]=((clock()-s)*1_000_000/freq) as u32;count+=1;
        }
    }
    let f=CreateFileA(b"meter.bin\0".as_ptr(),0x40000000,0,0,1,0x80,0);
    let mut wrote=0;
    if f== -1||WriteFile(f,times.as_ptr().cast(),(count*4)as u32,&mut wrote,0)==0||wrote!=count as u32*4{ExitProcess(88);}
    CloseHandle(f);close_wave();ExitProcess(0)
}}
"@
    [IO.File]::WriteAllText($hostfile, $code.Substring(0,$a)+$measure+[Environment]::NewLine+$code.Substring($b),$encoding)
    $prefix="meter"
    if($Serial) {
        $prefix="serial"
        $driver=Join-Path $scratch 'Build-Windows.ps1'
        [IO.File]::WriteAllText($driver,([IO.File]::ReadAllText($driver)).Replace('-Copt-level=3','--cfg sol_serial -Copt-level=3'),$encoding)
    }
    & (Join-Path $scratch 'Build-Windows.ps1') -Rustc $Rustc -SkipCheck |Out-Null
    $p=Start-Process -FilePath (Join-Path $scratch 'build\SolAverno.exe') -WorkingDirectory $scratch -WindowStyle Hidden -PassThru
    if(!$p.WaitForExit(120000)){throw "Timed out"}
    if ($p.ExitCode -ne 0){throw "Meter failed with $($p.ExitCode)"}
    $bytes=[IO.File]::ReadAllBytes((Join-Path $scratch "meter.bin"))
    if($bytes.Length -ne 341*4){throw "Meter count mismatch"}
    $times=foreach ($i in 0..340){[BitConverter]::ToUInt32($bytes,$i*4)}
    $result=[ordered]@{}
    $offset=0
    foreach($mode in 'lap','bridge','lobby','door','atlas','council','marina','zoom'){
       $n=if($mode -eq 'lap'){257}else{12}
       $v=$times[$offset..($offset+$n-1)]
       $q=$v|Sort-Object
       $result[$mode]=[ordered]@{count=$n;meanMs=[math]::Round(($v|Measure-Object -Average).Average/1000,2);medianMs=$q[[math]::Floor($n/2)]/1000;p95Ms=$q[[math]::Ceiling(0.95*$n)-1]/1000;over33ms=($v|Where-Object {$_ -gt 33333}|Measure-Object).Count}
       $offset+=$n
    }
    Copy-Item -LiteralPath "$scratch/meter.bin" -Destination "build/$prefix.bin"
    $result|ConvertTo-Json|Tee-Object -FilePath "build/$prefix.json"
}finally{Pop-Location}
