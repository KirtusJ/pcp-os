#![forbid(unsafe_code)]
//! Host-side evidence verifier for ONE pinned optical boot profile.
//! A passing bundle is internally consistent evidence, not authenticated attestation.
use pcpos_core::{sha256_hex, value::Value};
use std::{collections::BTreeMap, fs::{self, File}, io::Read, path::Path};

pub const ISO_BYTES: usize = 70_440_960;
pub const ISO_SHA: &str = "2e76936c78dccb2c269c898651f839b18dd9319b33a3d02b21f501325a741ab3";
pub const CODE_SHA: &str = "ad23261d43116abc3747d59a7837fbf578c9586a8993f4eeba064cd07eccb083";
pub const PPM_SHA: &str = "502f29e29ae07394c7f378629b868b713d03aceec1df256efbf2e68983366189";
pub const MEASUREMENT: &str = "52f8ab52fbb216fc765c845988a827635b3a1e351de36345b2e39ef0df485550";
pub const DESKTOP: &str = "desktop: 1920x1080 at 1x UI scale";
pub const LABELS: &str = include_str!("labels.txt");
const START: &str = "BdsDxe: starting Boot0001 \"UEFI QEMU DVD-ROM QM00001 \" from PciRoot(0x0)/Pci(0x1F,0x2)/Sata(0x0,0xFFFF,0x0)";
const KERNEL: &str = "PCP OS kernel 0.3.1 | x86_64 | new kernel, written in Rust | early";
const PROTECTIONS: &str = "protections: paging true, supervisor write protection true, no-execute true, long mode true";
const SUMMARY: &str = "ALL SELF-TESTS PASS. Present: user mode and preemptive processes; programs loaded from the loader's files; a display, a keyboard, sound and music where the machine has ones this kernel drives. Not present: storage that outlasts power, a mouse, network, a second processor.";
pub const SERIAL_MAX: usize = 1 << 20;
pub const QMP_MAX: usize = 1 << 20;
pub const PPM_BYTES: usize = b"P6\n1920 1080\n255\n".len() + 1920 * 1080 * 3;
pub const ARGS: &[&str] = &[
    "-machine", "q35", "-accel", "tcg", "-cpu", "max", "-smp", "1", "-m", "1024",
    "-drive", "if=pflash,unit=0,format=raw,readonly=on,file=code.fd",
    "-drive", "if=pflash,unit=1,format=raw,file=vars.fd",
    "-drive", "media=cdrom,format=raw,readonly=on,file=desktop.iso",
    "-boot", "order=d", "-nic", "none", "-display", "none", "-monitor", "none",
    "-serial", "file:serial.raw.log", "-S", "-qmp", "unix:qmp.sock,server=on,wait=off",
];
pub const COMMANDS: &[&str] = &[
    r#"{"execute":"qmp_capabilities","id":"caps"}"#,
    r#"{"execute":"cont","id":"cont"}"#,
    r#"{"execute":"screendump","arguments":{"filename":"desktop.ppm"},"id":"screen"}"#,
    r#"{"execute":"send-key","arguments":{"keys":[{"type":"qcode","data":"f10"}]},"id":"f10"}"#,
    r#"{"execute":"send-key","arguments":{"keys":[{"type":"qcode","data":"ret"}]},"id":"ret"}"#,
];
pub const FILES: &[(&str, usize)] = &[
    ("desktop.iso", ISO_BYTES), ("code.fd", 8 << 20), ("vars.initial.fd", 8 << 20),
    ("serial.log", SERIAL_MAX), ("desktop.ppm", PPM_BYTES), ("qmp.log", QMP_MAX),
    ("qemu-version.txt", 4096),
];

type R<T> = Result<T, String>;
fn need(ok: bool, why: &str) -> R<()> {
    if ok { Ok(()) } else { Err(why.to_owned()) }
}
fn is_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub fn read_bounded(path: &Path, max: usize) -> R<Vec<u8>> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    need(meta.file_type().is_file() && meta.len() <= max as u64, "not a bounded regular file")?;
    let mut out = Vec::new();
    File::open(path).map_err(|e| e.to_string())?.take(max as u64 + 1)
        .read_to_end(&mut out).map_err(|e| e.to_string())?;
    need(out.len() <= max, "input exceeds bound")?;
    Ok(out)
}
pub fn parse(bytes: &[u8]) -> R<Value> {
    Value::parse(bytes).map_err(|e| format!("strict JSON: {e:?}"))
}
pub fn obj(fields: &[(&str, Value)]) -> Value {
    Value::Map(fields.iter().map(|(k,v)| (k.to_string(), v.clone())).collect())
}
pub fn strval(s: &str) -> Value { Value::Str(s.to_owned()) }
fn map_len(v: &Value, n: usize) -> bool {
    matches!(v, Value::Map(m) if m.len() == n)
}
fn get_str<'a>(v: &'a Value, k: &str) -> R<&'a str> {
    v.get(k).and_then(Value::as_str).ok_or_else(|| format!("missing/invalid {k}"))
}
fn get_int(v: &Value, k: &str) -> R<i64> {
    v.get(k).and_then(Value::as_int).ok_or_else(|| format!("missing/invalid {k}"))
}
fn dec(s: &str) -> R<u64> {
    let n: u64 = s.parse().map_err(|_| "invalid decimal".to_owned())?;
    need(n.to_string() == s, "noncanonical decimal")?;
    Ok(n)
}
fn register_line(s: &str) -> R<()> {
    let rest = s.strip_prefix("kernel register: ").ok_or("register prefix")?;
    let (n, head) = rest.split_once(" events, head ").ok_or("register shape")?;
    need(dec(n)? > 0 && is_hex(head), "register count/head malformed")
}
fn heap_line(s: &str) -> R<()> {
    let rest = s.strip_prefix("kernel heap: ").ok_or("heap prefix")?;
    let (live, rest) = rest.split_once(" bytes in use, ").ok_or("heap live")?;
    let (carved, rest) = rest.split_once(" bytes ever carved; frames: ").ok_or("heap carved")?;
    let (free, rest) = rest.split_once(" of ").ok_or("heap free")?;
    let (total, rest) = rest.split_once(" free, ").ok_or("heap total")?;
    let (taken, rest) = rest.split_once(" handed out and ").ok_or("heap taken")?;
    let given = rest.strip_suffix(" given back since the start").ok_or("heap given")?;
    let (live, carved, free, total, taken, given) =
        (dec(live)?, dec(carved)?, dec(free)?, dec(total)?, dec(taken)?, dec(given)?);
    need(live <= carved && carved <= 16 * 1024 * 1024 && live % 16 == 0 && carved % 16 == 0
         && total == 247296 && free == total && taken == given,
         "terminal heap/frame census not consistent with clean return for this profile")
}
#[derive(Debug)]
pub struct SerialReport { pub sha256: String, pub passed: usize }
// Every decisive serial record is compared from this same byte buffer, as is its digest.
pub fn check_serial(bytes: &[u8]) -> R<SerialReport> {
    need(!bytes.is_empty() && bytes.len() <= SERIAL_MAX && bytes.ends_with(b"\n"), "incomplete/bounded serial required")?;
    let text = std::str::from_utf8(bytes).map_err(|_| "invalid serial UTF-8")?;
    let labels: Vec<&str> = LABELS.lines().collect();
    need(labels.len() == 72, "internal label oracle size")?;
    let cmd = format!("command line: image={MEASUREMENT} propose_image=dbbe37072047aeb56902b7b9d113827f504585b1c531a9d1b22d701f8121ad28");
    let measured = format!("running image (code and read-only data), SHA-256: {MEASUREMENT} (measured; equal to the value the loader named)");
    let mut want = vec![START.to_owned(), KERNEL.to_owned(), PROTECTIONS.to_owned(), cmd, measured, "self-test:".to_owned()];
    for (i, label) in labels.iter().enumerate() {
        if i == 71 { want.push(DESKTOP.to_owned()); }
        want.push(format!("  pass {label}"));
    }
    let reg_index = want.len();
    want.extend(["kernel register:".to_owned(), "kernel heap:".to_owned(), SUMMARY.to_owned()]);
    let mut at = 0;
    let reserved = ["BdsDxe: starting", "PCP OS kernel", "protections: paging", "long mode", "command line:",
        "running image (code and read-only data)", "self-test:", "  pass ", "desktop:", "kernel register:",
        "kernel heap:", "ALL SELF-TESTS PASS"];
    for (i, raw) in text.split_terminator('\n').enumerate() {
        let mut l = raw.strip_suffix('\r').unwrap_or(raw);
        // The pinned firmware emits LF-CR immediately before the first kernel line.
        if at == 1 && l == format!("\r{KERNEL}") { l = KERNEL; }
        let line = i + 1;
        need(!l.contains('\0'), "NUL in serial")?;
        if l.contains("  FAIL ") || l.contains("it is in SAFE") || l.contains("KERNEL STOPPED:")
            || l.contains("SELF-TEST(S) FAILED") || l.contains("self-tests that press keys were not run")
            || l.contains("memory above four gibibytes:") {
            return Err(format!("line {line}: failure, fatal stop, skip or wrong profile"));
        }
        if at == want.len() { return Err(format!("line {line}: data after final summary")); }
        if at >= 2 && l.bytes().any(|b| !(0x20..=0x7e).contains(&b)) {
            return Err(format!("line {line}: unexpected control/non-ASCII in kernel record"));
        }
        if !reserved.iter().any(|m| l.contains(m)) { continue; }
        let ok = if at == reg_index { register_line(l).is_ok() }
            else if at == reg_index+1 { heap_line(l).is_ok() }
            else { l == want[at] };
        if !ok { return Err(format!("line {line}: expected critical record {}: {}", at+1, want[at])); }
        at += 1;
    }
    need(at == want.len(), "missing critical serial record(s)")?;
    Ok(SerialReport { sha256: sha256_hex(bytes), passed: labels.len() })
}
pub fn check_ppm(bytes: &[u8]) -> R<()> {
    let header = b"P6\n1920 1080\n255\n";
    need(bytes.len() == PPM_BYTES && bytes.starts_with(header), "PPM shape/payload does not match exact profile")?;
    let pixels = &bytes[header.len()..];
    need(pixels.chunks_exact(3).any(|p| p != &pixels[..3]), "flat PPM")?;
    need(sha256_hex(bytes) == PPM_SHA, "PPM differs from pinned reference frame")
}
fn ack(v: &Value, id: &str) -> bool {
    map_len(v, 2) && v.get("id").and_then(Value::as_str) == Some(id)
        && v.get("return").is_some_and(|r| map_len(r, 0))
}
fn timestamp(v: &Value) -> bool {
    map_len(v, 2) && get_int(v, "seconds").is_ok_and(|n| n >= 0)
        && get_int(v, "microseconds").is_ok_and(|n| (0..1_000_000).contains(&n))
}
fn event(v: &Value, name: &str) -> bool {
    v.get("event").and_then(Value::as_str) == Some(name)
        && v.get("timestamp").is_some_and(timestamp)
}
fn resume(v: &Value) -> bool { map_len(v, 2) && event(v, "RESUME") }
fn shutdown(v: &Value) -> bool {
    map_len(v, 3) && event(v, "SHUTDOWN") && v.get("data").is_some_and(|d|
        map_len(d, 2) && d.get("guest") == Some(&Value::Bool(true))
        && d.get("reason").and_then(Value::as_str) == Some("guest-shutdown"))
}
fn greeting(v: &Value) -> bool {
    if !map_len(v, 1) { return false; }
    let Some(q) = v.get("QMP") else { return false; };
    let Some(ver) = q.get("version") else { return false; };
    let Some(n) = ver.get("qemu") else { return false; };
    map_len(q, 2) && matches!(q.get("capabilities"), Some(Value::List(_)))
        && map_len(ver, 2) && get_str(ver,"package").is_ok()
        && map_len(n, 3) && get_int(n,"major")==Ok(8) && get_int(n,"minor")==Ok(2)
        && get_int(n,"micro")==Ok(2)
}
// Raw JSON lines are preserved with directional prefixes. The complete transcript must match
// one of the two allowed cont/RESUME orderings. Unknown events fail closed.
pub fn check_qmp(bytes: &[u8]) -> R<()> {
    need(!bytes.is_empty() && bytes.len() <= QMP_MAX && bytes.ends_with(b"\n"), "incomplete/bounded QMP transcript required")?;
    let text = std::str::from_utf8(bytes).map_err(|_| "invalid QMP UTF-8")?;
    let mut rows = Vec::new();
    for line in text.split_terminator('\n') {
        let (dir, body) = line.split_once(' ').ok_or("QMP direction missing")?;
        need(dir == "<" || dir == ">", "unknown QMP direction")?;
        rows.push((dir, parse(body.as_bytes())?));
        need(rows.len() <= 13, "unexpected extra QMP record/event")?;
    }
    need(rows.len() == 13, "QMP transcript missing records")?;
    let sent = |i: usize, n: usize| -> R<()> {
        need(rows[i].0 == ">" && rows[i].1 == parse(COMMANDS[n].as_bytes())?, "unexpected QMP command or ordering")
    };
    let received = |i: usize, id: &str| -> R<()> {
        need(rows[i].0 == "<" && ack(&rows[i].1,id), "missing/failed/wrong QMP acknowledgement")
    };
    need(rows[0].0 == "<" && greeting(&rows[0].1), "wrong QMP greeting/version")?;
    sent(1,0)?; received(2,"caps")?; sent(3,1)?;
    need(rows[4].0 == "<" && rows[5].0 == "<" &&
         ((resume(&rows[4].1) && ack(&rows[5].1,"cont")) ||
          (ack(&rows[4].1,"cont") && resume(&rows[5].1))), "missing cont acknowledgement/RESUME")?;
    sent(6,2)?; received(7,"screen")?;
    sent(8,3)?; received(9,"f10")?;
    sent(10,4)?; received(11,"ret")?;
    need(rows[12].0 == "<" && shutdown(&rows[12].1), "no guest-initiated SHUTDOWN event")
}
pub fn launch_value(argv: &[String], exit: i64, hashes: BTreeMap<String, Value>) -> Value {
    obj(&[("schema",strval("pcpos-optical-boot-capture/1")),
          ("argv",Value::List(argv.iter().map(|s| strval(s)).collect())),
          ("exit_code",Value::Int(exit)), ("sha256",Value::Map(hashes))])
}
pub fn check_launch(v: &Value) -> R<()> {
    need(map_len(v,4) && get_str(v,"schema")? == "pcpos-optical-boot-capture/1", "unsupported capture schema")?;
    need(get_int(v,"exit_code")? == 0, "QEMU exit not zero")?;
    let Some(Value::List(argv)) = v.get("argv") else { return Err("missing argv".into()); };
    need(argv.len()==ARGS.len()+1, "wrong argv length")?;
    let exe = argv[0].as_str().ok_or("invalid executable")?;
    need(exe.starts_with('/') && exe.ends_with("/qemu-system-x86_64") && !exe.contains('\0'), "expected absolute QEMU executable path")?;
    need(argv[1..].iter().zip(ARGS).all(|(v,s)| v.as_str()==Some(*s)), "launch args differ from isolated capture profile")?;
    let hashes = v.get("sha256").ok_or("missing hashes")?;
    need(map_len(hashes, FILES.len()), "wrong artifact inventory")?;
    for (name, _) in FILES { need(is_hex(get_str(hashes,name)?), "invalid artifact digest")?; }
    Ok(())
}
/// Full-bundle result, distinct from the serial-only report. The manifest digest
/// identifies the exact raw capture.json bytes parsed by this invocation.
#[derive(Debug)]
pub struct BundleReport {
    pub serial: SerialReport,
    pub manifest_sha256: String,
    pub artifact_sha256: BTreeMap<String, String>,
}

pub const PROFILE_ID: &str = "pcpos-optical-boot-x86_64-uefi-1920x1080/1";

impl std::fmt::Display for BundleReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CAPTURE CONSISTENT; {} ordered labels; serial SHA-256 {}; manifest SHA-256 {}; profile {}; verifier {}; not authenticated attestation",
            self.serial.passed, self.serial.sha256, self.manifest_sha256,
            PROFILE_ID, env!("CARGO_PKG_VERSION"))
    }
}

// Evaluate predicates and digest from the same retained artifact buffer.
fn observe_artifact(name: &str, b: &[u8]) -> R<(String, Option<SerialReport>)> {
    match name {
        "desktop.iso" => need(b.len()==ISO_BYTES, "wrong ISO size")?,
        "serial.log" => {
            let s = check_serial(b)?;
            return Ok((s.sha256.clone(), Some(s)));
        },
        "desktop.ppm" => check_ppm(b)?,
        "qmp.log" => check_qmp(b)?,
        "qemu-version.txt" => {
            let s=std::str::from_utf8(b).map_err(|_|"invalid version text")?;
            need(s.lines().next().is_some_and(|l| l.starts_with("QEMU emulator version 8.2.2 ") || l=="QEMU emulator version 8.2.2"), "wrong QEMU version")?;
        },
        "vars.initial.fd" => need(!b.is_empty(), "empty initial NVRAM")?,
        _ => {},
    }
    Ok((sha256_hex(b), None))
}

// Private observation seam: unit tests can qualify report binding without
// pretending to possess the pinned native media. The public entry point always
// uses the bounded reader and the real artifact predicates.
fn verify_manifest(
    bytes: &[u8],
    mut observe: impl FnMut(&str, usize) -> R<(String, Option<SerialReport>)>,
) -> R<BundleReport> {
    let v = parse(bytes)?;
    check_launch(&v)?;
    let hashes = v.get("sha256").ok_or("missing hashes")?;
    let mut report = None;
    let mut observed = BTreeMap::new();
    for &(name, max) in FILES {
        let (digest, serial) = observe(name, max)?;
        need(digest==get_str(hashes,name)?, &format!("digest mismatch: {name}"))?;
        if name=="desktop.iso" { need(digest==ISO_SHA, "ISO does not match release pin")?; }
        if name=="code.fd" { need(digest==CODE_SHA, "firmware does not match receipt pin")?; }
        match (name, serial) {
            ("serial.log", Some(s)) => {
                need(s.sha256==digest, "serial report digest mismatch")?;
                report=Some(s);
            },
            ("serial.log", None) => return Err("missing serial report".into()),
            (_, Some(_)) => return Err("unexpected serial report".into()),
            (_, None) => {},
        }
        observed.insert(name.to_owned(), digest);
    }
    Ok(BundleReport {
        serial: report.ok_or("missing serial")?,
        manifest_sha256: sha256_hex(bytes),
        artifact_sha256: observed,
    })
}

pub fn verify_bundle(dir: &Path) -> R<BundleReport> {
    // One bounded acquisition. No path reread or JSON reserialization for the
    // final commitment, even if the on-disk pathname subsequently changes.
    let bytes = read_bounded(&dir.join("capture.json"), 32*1024)?;
    verify_manifest(&bytes, |name, max| {
        let b = read_bounded(&dir.join(name), max)?;
        observe_artifact(name, &b)
    })
}

#[cfg(test)]
mod manifest_binding_tests {
    use super::*;

    const HIST: &[u8] = include_bytes!("../tests/fixtures/run3.serial");

    // Constructed manifest claims and observation seam, NOT a native capture.
    // The real historical serial predicate runs; pinned media are not recreated.
    fn claims(vars: &str) -> BTreeMap<String, String> {
        FILES.iter().map(|&(name, _)| {
            let digest = match name {
                "desktop.iso" => ISO_SHA.to_owned(),
                "code.fd" => CODE_SHA.to_owned(),
                "desktop.ppm" => PPM_SHA.to_owned(),
                "serial.log" => sha256_hex(HIST),
                "vars.initial.fd" => sha256_hex(vars.as_bytes()),
                _ => sha256_hex(name.as_bytes()),
            };
            (name.to_owned(), digest)
        }).collect()
    }

    fn manifest(hashes: &BTreeMap<String, String>) -> Vec<u8> {
        let argv = std::iter::once("/usr/bin/qemu-system-x86_64".to_owned())
            .chain(ARGS.iter().map(|a| a.to_string())).collect::<Vec<_>>();
        launch_value(&argv, 0, hashes.iter().map(|(k,v)| (k.clone(),strval(v))).collect())
            .canonical_json()
    }

    fn observe(hashes: &BTreeMap<String,String>, name: &str) -> R<(String, Option<SerialReport>)> {
        if name == "serial.log" {
            observe_artifact(name, HIST)
        } else {
            Ok((hashes.get(name).ok_or("missing test observation")?.clone(), None))
        }
    }

    #[test]
    fn exact_manifest_bytes_not_serial_or_reserialized_identity() {
        let a = claims("variables A");
        let b = claims("variables B");
        let ma = manifest(&a);
        let mb = manifest(&b);
        // Same parsed value, different exact bytes.
        let spaced = [b" \n".as_slice(), ma.as_slice(), b"\n".as_slice()].concat();
        assert_eq!(parse(&ma).unwrap(), parse(&spaced).unwrap());
        let ra = verify_manifest(&ma, |n,_| observe(&a,n)).unwrap();
        let rb = verify_manifest(&mb, |n,_| observe(&b,n)).unwrap();
        let rs = verify_manifest(&spaced, |n,_| observe(&a,n)).unwrap();
        assert_eq!(ra.serial.sha256, rb.serial.sha256);
        assert_eq!(ra.serial.sha256, rs.serial.sha256);
        assert_eq!(ra.manifest_sha256, sha256_hex(&ma));
        assert_eq!(rb.manifest_sha256, sha256_hex(&mb));
        assert_eq!(rs.manifest_sha256, sha256_hex(&spaced));
        assert_ne!(ra.manifest_sha256, rb.manifest_sha256);
        assert_ne!(ra.manifest_sha256, rs.manifest_sha256);
        assert_eq!(ra.artifact_sha256, a);
        assert_eq!(rb.artifact_sha256, b);
        assert_eq!(rs.artifact_sha256, a);
        assert_ne!(ra.to_string(), rb.to_string());
        assert_ne!(ra.to_string(), rs.to_string());
        assert!(ra.to_string().contains(&format!("serial SHA-256 {}; manifest SHA-256 {}",
            ra.serial.sha256, ra.manifest_sha256)));
        assert!(ra.to_string().contains("not authenticated attestation"));
    }

    #[test]
    fn no_bundle_report_on_any_observation_mismatch_or_refusal() {
        let a = claims("variables A");
        let ma = manifest(&a);
        for &(target, _) in FILES {
            let mut wrong = a.clone();
            wrong.insert(target.to_owned(), "0".repeat(64));
            let bad = manifest(&wrong);
            assert!(verify_manifest(&bad, |n,_| observe(&a,n)).is_err(),
                "mismatched manifest entry accepted: {target}");
            assert!(verify_manifest(&ma, |n,_| {
                if n == target { return Err("injected observation failure".into()); }
                observe(&a,n)
            }).is_err(), "failed observation accepted: {target}");
        }
        assert!(verify_manifest(&ma, |n,_| {
            if n == "serial.log" {
                return Ok((sha256_hex(HIST), None));
            }
            observe(&a,n)
        }).is_err());
        assert!(verify_manifest(&ma, |n,_| {
            if n == "serial.log" {
                return Ok((sha256_hex(HIST), Some(SerialReport {
                    sha256: "0".repeat(64), passed: 72
                })));
            }
            observe(&a,n)
        }).is_err());
        // Malformed manifest is refused before any artifact observation.
        assert!(verify_manifest(b"{}", |_,_| panic!("invalid manifest reached observations")).is_err());
    }
}
