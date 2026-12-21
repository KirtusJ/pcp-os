//! Host checks shared with the optional freestanding build. No OS SDK.
#![forbid(unsafe_code)]
mod citation;
mod composer;
#[allow(dead_code)]
#[path = "../src/link.rs"]
mod link;
#[allow(dead_code)]
#[path = "../src/wire.rs"]
mod wire;
use citation::{cite, navigate, Direction::*};
use composer::{rows, Focus, DRAFT, PAGE};

fn opened(text: &str, id: u64) -> Focus {
    let mut view = Focus::new(id);
    view.lines = rows(text, |_, _| {});
    view
}

#[test]
fn marks_and_escaped_rows() {
    let mut trials = 0;
    for width in [
        0usize, 1, 2, 45, 89, 90, 91, 92, 93, 94, 170, 184, 918, 919, 920, 921, 922, 923, 924, 925,
        926, 927, 928, 929, 930, 1912, 2335,
    ] {
        for piece in ["λ", "絵", "🦜", "\t", "\\", " a b", "e\u{301}"] {
            let body = format!(
                "{}{}\n\n{}\n\n{}{}\n",
                "a".repeat(width),
                piece,
                piece,
                piece,
                "m".repeat(width / 2)
            );
            let mut a = opened(&body, u64::MAX - 1);
            let mut start = 0;
            let total = body.lines().count();
            for (i, line) in body.lines().enumerate() {
                let m = navigate(&mut a, u64::MAX - 1, &body, Next).unwrap();
                assert_eq!(m.line, i + 1);
                assert_eq!(m.total, total);
                assert_eq!(m.start, start);
                assert_eq!(m.end, start + line.len());
                assert_eq!(m.scalar, body[..start].chars().count());
                assert_eq!(&body[m.start..m.end], line);
                assert_eq!(a.first, m.top / PAGE * PAGE);
                assert_eq!(m.bottom - m.top, rows(line, |_, _| {}));
                assert!(m.bottom <= a.lines);
                start = m.end + 1;
                trials += 1;
            }
            assert_eq!(start, body.len());
            assert!(a.latest(u64::MAX));
            assert_eq!(a.selected, u64::MAX - 1);
            assert_eq!(
                navigate(&mut a, u64::MAX - 1, &body, Next).unwrap().line,
                total
            );
            assert_eq!(
                navigate(&mut a, u64::MAX - 1, &body, Previous)
                    .unwrap()
                    .line,
                total - 1
            );
            assert!(navigate(&mut a, u64::MAX, &body, Previous).is_none());
            a.page(false);
            assert!(a.mark.is_none());
        }
    }
    assert_eq!(trials, 945);
    println!("{trials} independent line offsets and display positions");
}

#[test]
fn draft_is_transactional() {
    let text = "a\n\nabc";
    let expected = b"[#42:L2 bytes 2..2] ";
    for len in 0..=DRAFT {
        let mut view = opened(text, 42);
        for _ in 0..len {
            view.add(b'X');
        }
        navigate(&mut view, 42, text, Next).unwrap();
        navigate(&mut view, 42, text, Next).unwrap();
        let original = view.buf;
        assert!(view.latest(44));
        assert_eq!(view.selected, 42);
        assert!(cite(&mut view, 44).is_err());
        view.target = 41;
        assert!(cite(&mut view, 42).is_err());
        assert_eq!(view.target, 41);
        assert_eq!(view.used, len);
        assert_eq!(view.buf, original);
        view.target = 0;
        let need = len + usize::from(len > 0) + expected.len();
        let result = cite(&mut view, 42);
        if need > DRAFT {
            assert!(result.is_err());
            assert_eq!(view.buf, original);
            assert_eq!((view.used, view.target), (len, 0));
        } else {
            result.unwrap();
            assert_eq!((view.used, view.target), (need, 42));
            assert_eq!(&view.buf[..len], &original[..len]);
            if len > 0 {
                assert_eq!(view.buf[len], b' ');
            }
            assert_eq!(&view.buf[need - expected.len()..need], expected);
        }
        view.move_to(43);
        assert!(cite(&mut view, 43).is_err());
        assert!(view.mark.is_none());
    }
}

#[test]
fn extremes() {
    let mut text = "\n".repeat(wire::MAX - wire::HEAD - 1);
    text.push('z');
    let mut v = opened(&text, 1);
    let last = navigate(&mut v, 1, &text, Previous).unwrap();
    assert_eq!(
        (last.start, last.end, last.line),
        (text.len() - 1, text.len(), text.len())
    );
    text.push('!');
    assert!(navigate(&mut v, 1, &text, Previous).is_none());
    assert!(navigate(&mut v, 1, "", Previous).is_none());
    let mut blank = opened("\na", 1);
    let hit = navigate(&mut blank, 1, "\na", Next).unwrap();
    assert_eq!((hit.top, hit.bottom, hit.start, hit.end), (0, 1, 0, 0));
}
