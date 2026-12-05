//! Explicitly requested, isolated QEMU replay. Never runs automatically during tests.
use pcpos_boot_verifier::{read_bounded, parse, launch_value, strval, verify_bundle, ARGS, COMMANDS,
    ISO_BYTES, ISO_SHA, CODE_SHA, SERIAL_MAX, QMP_MAX, DESKTOP, FILES};
use pcpos_core::{sha256_hex, value::Value};
use std::{collections::BTreeMap, fs::{self, File, OpenOptions}, io::{BufRead, BufReader, Read, Write},
    os::unix::{fs::DirBuilderExt, net::UnixStream}, path::Path,
    process::{Child, Command, Stdio}, thread, time::{Duration, Instant}};

type R<T> = Result<T,String>;
fn io<T>(r: std::io::Result<T>)->R<T> { r.map_err(|e| e.to_string()) }
fn need(ok:bool, why:&str)->R<()> { if ok { Ok(()) } else { Err(why.into()) } }
fn new_file(path:&Path)->R<File> { io(OpenOptions::new().write(true).create_new(true).open(path)) }
fn save(path:&Path,b:&[u8])->R<()> {
    let mut f=new_file(path)?;
    io(f.write_all(b))?;
    io(f.sync_all())
}
// RAII: on all errors, kill and reap only the child started by this invocation.
struct Guest(Child);
impl Drop for Guest {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _=self.0.kill();
            let _=self.0.wait();
        }
    }
}
struct Qmp {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    log: File,
    bytes:usize,
}
impl Qmp {
    fn record(&mut self, direction:&[u8], b:&[u8])->R<()> {
        self.bytes=self.bytes.checked_add(direction.len()+b.len()).ok_or("QMP size overflow")?;
        need(self.bytes<=QMP_MAX,"QMP transcript bound")?;
        io(self.log.write_all(direction))?;
        io(self.log.write_all(b))?;
        io(self.log.flush())
    }
    fn recv(&mut self)->R<Option<Value>> {
        let mut b=Vec::new();
        let n=io((&mut self.reader).take(65537).read_until(b'\n',&mut b))?;
        if n==0 { return Ok(None); }
        self.record(b"< ",&b)?;
        need(n<=65536 && b.ends_with(b"\n"),"incomplete/oversized QMP line")?;
        Ok(Some(parse(&b)?))
    }
    fn send(&mut self,n:usize,id:&str)->R<()> {
        let mut b=COMMANDS[n].as_bytes().to_vec();
        b.push(b'\n');
        self.record(b"> ",&b)?;
        io(self.writer.write_all(&b))?;
        for _ in 0..16 {
            let v=self.recv()?.ok_or("QMP closed before command acknowledgement")?;
            if let Some(event)=v.get("event") {
                need(event.as_str()==Some("RESUME") && n==1,"unexpected QMP event before acknowledgement")?;
                continue;
            }
            need(v.get("id").and_then(Value::as_str)==Some(id)
                && matches!(v.get("return"),Some(Value::Map(m)) if m.is_empty())
                && v.get("error").is_none(),"QMP command did not receive matching successful acknowledgement")?;
            return Ok(());
        }
        Err("too many QMP events before acknowledgement".into())
    }
}
fn wait_desktop(guest:&mut Guest,path:&Path)->R<()> {
    let end=Instant::now()+Duration::from_secs(180);
    loop {
        if io(guest.0.try_wait())?.is_some() { return Err("QEMU exited before desktop".into()); }
        if path.exists() {
            let b=read_bounded(path,SERIAL_MAX)?;
            // Readiness trigger only. The final retained buffer is checked independently.
            if b.split_inclusive(|c|*c==b'\n').any(|line|
                line.strip_suffix(b"\r\n").or_else(||line.strip_suffix(b"\n"))==Some(DESKTOP.as_bytes())) {
                return Ok(());
            }
        }
        need(Instant::now()<end,"desktop timeout")?;
        thread::sleep(Duration::from_millis(100));
    }
}
pub fn capture(out:&Path,iso:&Path,code:&Path,vars:&Path,qemu:&Path)->R<()> {
    let exe=io(fs::canonicalize(qemu))?;
    let name=exe.to_str().ok_or("non-UTF8 QEMU path")?;
    need(name.ends_with("/qemu-system-x86_64"),"explicit x86-64 QEMU executable required")?;
    // Validate the exact selected source bytes before executing QEMU.
    let i=read_bounded(iso,ISO_BYTES)?;
    need(i.len()==ISO_BYTES && sha256_hex(&i)==ISO_SHA,"ISO pin mismatch")?;
    let c=read_bounded(code,8<<20)?;
    need(sha256_hex(&c)==CODE_SHA,"OVMF code pin mismatch")?;
    let v=read_bounded(vars,8<<20)?;
    need(!v.is_empty(),"empty OVMF variables")?;
    io(fs::DirBuilder::new().mode(0o700).create(out))?;
    let out=io(fs::canonicalize(out))?;
    save(&out.join("desktop.iso"),&i)?;
    save(&out.join("code.fd"),&c)?;
    save(&out.join("vars.initial.fd"),&v)?;
    save(&out.join("vars.fd"),&v)?;
    drop(i);drop(c);drop(v);
    // Unix-domain socket length is bounded; refuse too-long output path before launch.
    need(out.join("qmp.sock").as_os_str().as_encoded_bytes().len()<100,"output directory too long for QMP Unix socket")?;
    let version=io(Command::new(&exe).arg("--version").output())?;
    need(version.status.success() && version.stdout.len()<=4096,"QEMU version query failed")?;
    let version_line=std::str::from_utf8(&version.stdout).map_err(|_|"invalid QEMU version")?;
    need(version_line.lines().next().is_some_and(|l|l.starts_with("QEMU emulator version 8.2.2 ") || l=="QEMU emulator version 8.2.2"),"QEMU 8.2.2 required for this profile")?;
    save(&out.join("qemu-version.txt"),&version.stdout)?;
    let argv:Vec<String>=std::iter::once(name.to_owned()).chain(ARGS.iter().map(|a|a.to_string())).collect();
    let argv_value=Value::List(argv.iter().map(|a|strval(a)).collect());
    save(&out.join("argv.before-launch.json"),&argv_value.canonical_json())?;
    let stdout=new_file(&out.join("qemu.stdout"))?;
    let stderr=new_file(&out.join("qemu.stderr"))?;
    let mut guest=Guest(io(Command::new(&exe).args(ARGS).current_dir(&out)
        .stdin(Stdio::null()).stdout(Stdio::from(stdout)).stderr(Stdio::from(stderr)).spawn())?);
    let socket=out.join("qmp.sock");
    let end=Instant::now()+Duration::from_secs(15);
    let stream=loop {
        match UnixStream::connect(&socket) {
            Ok(s)=>break s,
            Err(e)=>{
                if Instant::now()>=end || io(guest.0.try_wait())?.is_some() {
                    return Err(format!("QMP unavailable: {e}"));
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    };
    io(stream.set_read_timeout(Some(Duration::from_secs(10))))?;
    io(stream.set_write_timeout(Some(Duration::from_secs(10))))?;
    let mut q=Qmp { reader:BufReader::new(io(stream.try_clone())?),writer:stream,
        log:new_file(&out.join("qmp.log"))?,bytes:0 };
    let hello=q.recv()?.ok_or("no QMP greeting")?;
    need(hello.get("QMP").is_some(),"invalid QMP greeting")?;
    q.send(0,"caps")?;
    q.send(1,"cont")?;
    // RESUME may be emitted after cont's response. Consume it before the next command.
    // The complete transcript verifier requires exactly one RESUME, in either order.
    // If it was already read by send(), do not wait for a second event.
    // Track this from the existing transcript, not by assuming cont acknowledgement is RESUME.
    let prefix=read_bounded(&out.join("qmp.log"),QMP_MAX)?;
    let already=std::str::from_utf8(&prefix).map_err(|_|"QMP prefix UTF-8")?
        .lines().filter_map(|l|l.strip_prefix("< ")).filter_map(|l|parse(l.as_bytes()).ok())
        .any(|x|x.get("event").and_then(Value::as_str)==Some("RESUME"));
    if !already {
        let ev=q.recv()?.ok_or("no RESUME event")?;
        need(ev.get("event").and_then(Value::as_str)==Some("RESUME"),"expected RESUME")?;
    }
    wait_desktop(&mut guest,&out.join("serial.raw.log"))?;
    thread::sleep(Duration::from_secs(5));
    q.send(2,"screen")?;
    q.send(3,"f10")?;
    thread::sleep(Duration::from_millis(1500));
    q.send(4,"ret")?;
    io(q.writer.set_read_timeout(Some(Duration::from_secs(120))))?;
    let shutdown=q.recv()?.ok_or("missing SHUTDOWN event")?;
    need(shutdown.get("event").and_then(Value::as_str)==Some("SHUTDOWN"),"expected SHUTDOWN event")?;
    // Capture until EOF: do not overlook a later reset or another event.
    need(q.recv()?.is_none(),"unexpected event after SHUTDOWN")?;
    io(q.log.sync_all())?;
    drop(q);
    let deadline=Instant::now()+Duration::from_secs(10);
    let status=loop {
        if let Some(s)=io(guest.0.try_wait())? { break s; }
        need(Instant::now()<deadline,"QEMU did not exit after shutdown")?;
        thread::sleep(Duration::from_millis(50));
    };
    let rc=status.code().ok_or("QEMU terminated by signal")?;
    // Child has exited; one final captured serial buffer is the retained file.
    let serial=read_bounded(&out.join("serial.raw.log"),SERIAL_MAX)?;
    save(&out.join("serial.log"),&serial)?;
    let mut hashes=BTreeMap::new();
    for (file,limit) in FILES {
        let digest=if *file=="serial.log" { sha256_hex(&serial) }
            else { sha256_hex(&read_bounded(&out.join(file),*limit)?) };
        hashes.insert(file.to_string(),strval(&digest));
    }
    let manifest=launch_value(&argv,i64::from(rc),hashes);
    save(&out.join("capture.json"),&manifest.canonical_json())?;
    let result=verify_bundle(&out)?;
    println!("CAPTURE CONSISTENT; {} ordered labels; SHA-256 {}; not authenticated attestation",
        result.passed,result.sha256);
    Ok(())
}
