use pcpos_boot_verifier::*;
use pcpos_core::{value::Value, sha256_hex};
use std::collections::BTreeMap;

const HIST: &[u8] = include_bytes!("fixtures/run3.serial");

#[test]
fn historical_serial_only_positive() {
    let r = check_serial(HIST).expect("historical fixture must satisfy serial predicates only");
    assert_eq!(r.passed,72);
    assert_eq!(r.sha256,sha256_hex(HIST));
    assert_eq!(r.sha256,"921b58b9e9c844f005cc3cee870a01b893d413f6b57f76a5bbea3af78ac7d846");
}

fn mutate_serial(from:&str,to:&str) {
    let s=std::str::from_utf8(HIST).unwrap();
    assert!(s.contains(from),"mutation anchor absent: {from}");
    assert!(check_serial(s.replacen(from,to,1).as_bytes()).is_err(),"accepted mutation {to}");
}

#[test]
fn serial_identity_order_and_completion() {
    let first = LABELS.lines().next().unwrap();
    let second=LABELS.lines().nth(1).unwrap();
    mutate_serial(&format!("  pass {first}\r\n"),"");
    mutate_serial(first,second);
    mutate_serial(first,&format!("{first} (extra)"));
    mutate_serial(&format!("  pass {first}\r\n"),&format!("  pass {first}\r\n  pass {first}\r\n"));
    let s=std::str::from_utf8(HIST).unwrap();
    let a=format!("  pass {first}");
    let b=format!("  pass {second}");
    let swapped=s.replace(&a,"TEMP_LABEL").replace(&b,&a).replace("TEMP_LABEL",&b);
    assert!(check_serial(swapped.as_bytes()).is_err());
    mutate_serial(DESKTOP,"desktop: 1920x1080 at 2x UI scale");
    mutate_serial(DESKTOP,&format!("prefix {DESKTOP}"));
    mutate_serial("long mode true","long mode false");
    mutate_serial(MEASUREMENT,&"0".repeat(64));
    mutate_serial("ALL SELF-TESTS PASS.","ALL SELF-TESTS PASS. EXTRA");
    mutate_serial("247296 of 247296 free","247295 of 247296 free");
    mutate_serial("249367 given back","249366 given back");
    mutate_serial("ALL SELF-TESTS PASS.","KERNEL STOPPED: fatal\r\nALL SELF-TESTS PASS.");
    mutate_serial(DESKTOP,&format!("  FAIL negative control\r\n{DESKTOP}"));
    mutate_serial(DESKTOP,&format!("it is in SAFE\r\n{DESKTOP}"));
    mutate_serial("self-test:","BdsDxe: starting another boot\r\nself-test:");
    assert!(check_serial(&HIST[..HIST.len()-1]).is_err());
    assert!(check_serial(&[HIST,HIST].concat()).is_err());
    assert!(check_serial(&[HIST,b"late fatal text\n"].concat()).is_err());
    assert!(check_serial(b"").is_err());
}

#[test]
fn every_pass_label_is_required() {
    let s=std::str::from_utf8(HIST).unwrap();
    let records:Vec<_>=s.split_inclusive('\n').collect();
    let mut seen=0;
    for (i,line) in records.iter().enumerate() {
        if !line.starts_with("  pass ") {continue;}
        seen+=1;
        let mut removed=records.clone();
        removed.remove(i);
        assert!(check_serial(removed.concat().as_bytes()).is_err(),"missing label {seen}");
        let mut duplicate=records.clone();
        duplicate.insert(i,line);
        assert!(check_serial(duplicate.concat().as_bytes()).is_err(),"duplicated label {seen}");
        let mut replaced=records.clone();
        replaced[i]="  pass invented success\r\n";
        assert!(check_serial(replaced.concat().as_bytes()).is_err(),"invented label {seen}");
    }
    assert_eq!(seen,72);
}

fn qmp_rows()->Vec<String> {
    let greet=r#"{"QMP":{"version":{"qemu":{"major":8,"minor":2,"micro":2},"package":"test"},"capabilities":["oob"]}}"#;
    let resume=r#"{"event":"RESUME","timestamp":{"seconds":10,"microseconds":0}}"#;
    let shutdown=r#"{"event":"SHUTDOWN","data":{"guest":true,"reason":"guest-shutdown"},"timestamp":{"seconds":20,"microseconds":0}}"#;
    let ack=|id:&str|format!("< {{\"return\":{{}},\"id\":\"{id}\"}}");
    vec![format!("< {greet}"),format!("> {}",COMMANDS[0]),ack("caps"),
        format!("> {}",COMMANDS[1]),format!("< {resume}"),ack("cont"),
        format!("> {}",COMMANDS[2]),ack("screen"),format!("> {}",COMMANDS[3]),ack("f10"),
        format!("> {}",COMMANDS[4]),ack("ret"),format!("< {shutdown}")]
}
fn transcript(rows:&[String])->String {rows.join("\n")+"\n"}

#[test]
fn qmp_positive_and_refusals() {
    let rows=qmp_rows();
    let good=transcript(&rows);
    check_qmp(good.as_bytes()).unwrap();
    let mut swapped=rows.clone();
    swapped.swap(4,5);
    check_qmp(transcript(&swapped).as_bytes()).unwrap();
    for i in 0..rows.len() {
        let mut missing=rows.clone();missing.remove(i);
        assert!(check_qmp(transcript(&missing).as_bytes()).is_err());
        let mut duplicate=rows.clone();duplicate.insert(i,rows[i].clone());
        assert!(check_qmp(transcript(&duplicate).as_bytes()).is_err());
    }
    for (old,new) in [
        ("\"guest\":true","\"guest\":false"),
        ("guest-shutdown","host-qmp-quit"),
        ("\"event\":\"SHUTDOWN\"","\"event\":\"RESET\""),
        ("\"id\":\"ret\"","\"id\":\"wrong\""),
        ("\"return\":{}","\"error\":{\"class\":\"GenericError\"}"),
        ("\"guest\":true","\"guest\":false,\"guest\":true"),
        ("\"data\":\"ret\"","\"data\":\"esc\""),
        ("\"microseconds\":0","\"microseconds\":1000000"),
        ("\"micro\":2","\"micro\":3"),
    ] {
        assert!(good.contains(old));
        assert!(check_qmp(good.replacen(old,new,1).as_bytes()).is_err(),"accepted {new}");
    }
    assert!(check_qmp(&good.as_bytes()[..good.len()-1]).is_err());
    assert!(check_qmp(format!("{good}< {{\"event\":\"RESET\"}}\n").as_bytes()).is_err());
}

fn launch()->Value {
    let argv=std::iter::once("/usr/bin/qemu-system-x86_64".to_owned())
        .chain(ARGS.iter().map(|s|s.to_string())).collect::<Vec<_>>();
    let hashes=FILES.iter().map(|(s,_)|(s.to_string(),strval(&"a".repeat(64)))).collect::<BTreeMap<_,_>>();
    launch_value(&argv,0,hashes)
}

#[test]
fn launch_and_digest_inventory() {
    let v=launch();
    check_launch(&v).unwrap();
    let good=String::from_utf8(v.canonical_json()).unwrap();
    for (old,new) in [
        ("\"exit_code\":0","\"exit_code\":1"),
        ("\"exit_code\":0","\"exit_code\":1,\"exit_code\":0"),
        ("\"-nic\",\"none\"","\"-nic\",\"user\""),
        ("\"-S\"","\"-S\",\"-no-reboot\""),
        ("\"serial.log\":","\"other.log\":"),
        ("pcpos-optical-boot-capture/1","pcpos-optical-boot-capture/2"),
    ] {
        assert!(good.contains(old));
        let bad=good.replacen(old,new,1);
        assert!(parse(bad.as_bytes()).and_then(|v|check_launch(&v)).is_err(),"accepted {bad}");
    }
}
#[test]
fn ppm_negative_controls() {
    assert!(check_ppm(b"P6\n1920 1080\n255\n").is_err());
    let mut ppm=b"P6\n1920 1080\n255\n".to_vec();
    ppm.resize(PPM_BYTES,0);
    assert!(check_ppm(&ppm).is_err());
    ppm[PPM_BYTES-1]=1;
    assert!(check_ppm(&ppm).is_err(),"nonflat but unpinned image");
    ppm.push(0);
    assert!(check_ppm(&ppm).is_err());
}
