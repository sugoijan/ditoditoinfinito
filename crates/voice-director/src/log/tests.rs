use super::*;

fn take(path: &str, n: u8) -> TakeId {
    TakeId::of(path, &[n; 32])
}

/// A log with something in each of its fields.
fn sample() -> AnnouncerLog {
    let mut log = AnnouncerLog::new(
        0x0123_4567_89ab_cdef,
        "voice-director-v0",
        LogAnnouncer {
            id: "bundled:clank".into(),
            choice: "en+ja -rude".into(),
        },
    );
    log.moments = vec![
        LogMoment {
            at: -2.5,
            kind: "ready".into(),
            class: Some(Class::Opening),
            sense: Some(Sense::Neutral),
            until: Some(-1.25),
            subject: None,
            line: None,
        },
        LogMoment {
            at: 12.000_001,
            kind: "combo".into(),
            class: Some(Class::Remark),
            sense: Some(Sense::Praise),
            until: None,
            subject: None,
            line: Some("Combo100".into()),
        },
        LogMoment {
            at: 12.000_001,
            kind: "mistake".into(),
            class: None,
            sense: None,
            until: None,
            subject: Some(3),
            line: None,
        },
    ];
    log.lines = vec![
        LogLine {
            moment: 0,
            line: "Ready".into(),
            take: take("ready/1.ogg", 1),
            start: -2.4,
            end: Some(-1.2),
            cut: None,
        },
        LogLine {
            moment: 1,
            line: "Combo100".into(),
            take: take("combo/100.ogg", 2),
            start: 12.03,
            end: Some(13.0),
            cut: Some(LogCut {
                at: 12.5,
                fade: 0.06,
            }),
        },
        LogLine {
            moment: 1,
            line: "Combo100".into(),
            take: take("combo/100.ogg", 2),
            start: 30.0,
            end: Some(31.000_001),
            cut: None,
        },
    ];
    log.results = vec![LogTake {
        line: "Cheer".into(),
        take: take("cheer/1.ogg", 3),
    }];
    log
}

#[test]
fn a_log_reads_back_as_it_was_packed() {
    let log = sample();
    assert_eq!(AnnouncerLog::unpack(&log.pack()), Some(log.clone()));
    assert_eq!(AnnouncerLog::read(&log.to_text()), Some(log.clone()));
    // An empty one too.
    let empty = AnnouncerLog::new(0, "", LogAnnouncer::default());
    assert_eq!(AnnouncerLog::unpack(&empty.pack()), Some(empty));
}

#[test]
fn its_packed_form_holds_each_string_and_take_once() {
    let log = sample();
    let packed = log.pack();
    let count = |needle: &[u8]| {
        packed
            .windows(needle.len())
            .filter(|w| *w == needle)
            .count()
    };
    assert_eq!(count(b"Combo100"), 1);
    assert_eq!(count(b"combo/100.ogg"), 1);
    assert_eq!(count(&log.lines[1].take.hash.to_le_bytes()), 1);
    // Its version first, then its seed.
    assert_eq!(packed[0], LOG_VERSION as u8);
    assert_eq!(packed[1..9], 0x0123_4567_89ab_cdef_u64.to_le_bytes());
    // A results' take said in play too: once.
    let mut log = sample();
    log.results.push(LogTake {
        line: "Combo100".into(),
        take: take("combo/100.ogg", 2),
    });
    let packed = log.pack();
    let count = |needle: &[u8]| {
        packed
            .windows(needle.len())
            .filter(|w| *w == needle)
            .count()
    };
    assert_eq!(count(b"combo/100.ogg"), 1);
    assert_eq!(AnnouncerLog::unpack(&packed), Some(log));
}

/// Version 1 (round S2c's), with no results' part, reads as ever, and
/// packs again as it was.
#[test]
fn a_version_1_log_reads() {
    let mut log = sample();
    log.version = 1;
    log.results.clear();
    for l in &mut log.lines {
        l.end = None;
    }
    let packed = log.pack();
    assert_eq!(packed[0], 1);
    assert_eq!(AnnouncerLog::unpack(&packed), Some(log.clone()));
    // Its results, were any set, are not in version 1's form.
    let mut with = log.clone();
    with.results.push(LogTake {
        line: "Cheer".into(),
        take: take("cheer/1.ogg", 9),
    });
    assert_eq!(with.pack(), packed);
    // As version 2 it lacks its results' part.
    let mut two = packed.clone();
    two[0] = 2;
    assert_eq!(AnnouncerLog::unpack(&two), None);
}

#[test]
fn a_log_of_another_version_is_none() {
    let mut packed = sample().pack();
    packed[0] = 3;
    assert_eq!(AnnouncerLog::unpack(&packed), None);
    packed[0] = 0;
    assert_eq!(AnnouncerLog::unpack(&packed), None);
    // A version of more than one byte.
    let mut later = vec![0x80, 0x01];
    later.extend_from_slice(&sample().pack()[1..]);
    assert_eq!(AnnouncerLog::unpack(&later), None);
}

#[test]
fn a_damaged_log_is_none_never_a_panic() {
    let packed = sample().pack();
    // Cut short anywhere.
    for n in 0..packed.len() {
        assert_eq!(AnnouncerLog::unpack(&packed[..n]), None, "{n} bytes");
    }
    // A byte left over.
    let mut longer = packed.clone();
    longer.push(0);
    assert_eq!(AnnouncerLog::unpack(&longer), None);
    // Every byte changed every way: whatever it reads as, never a panic,
    // and what reads packs again to the same bytes or reads the same.
    for i in 0..packed.len() {
        for b in 0..=255u8 {
            let mut d = packed.clone();
            d[i] = b;
            if let Some(log) = AnnouncerLog::unpack(&d) {
                assert_eq!(AnnouncerLog::unpack(&log.pack()), Some(log));
            }
        }
    }
    // Not base64, not a log at all, a huge count.
    for text in ["", "!!!", "not a log", "AAAA", "Af////////////////8P"] {
        assert_eq!(AnnouncerLog::read(text), None, "{text}");
    }
    let mut huge = vec![1u8];
    huge.extend_from_slice(&[0; 8]);
    huge.extend_from_slice(&[0xff, 0xff, 0xff, 0xff, 0x0f]);
    assert_eq!(AnnouncerLog::unpack(&huge), None);
}

#[test]
fn a_class_or_sense_a_later_version_names_is_none() {
    // A log whose string table names a class this build does not know.
    let mut log = sample();
    log.moments[1].class = Some(Class::Urgent);
    let packed = log.pack();
    let at = packed
        .windows(6)
        .position(|w| w == b"urgent")
        .expect("named");
    let mut d = packed.clone();
    d[at..at + 6].copy_from_slice(b"urgenz");
    let read = AnnouncerLog::unpack(&d).expect("reads");
    assert_eq!(read.moments[1].class, None);
    assert_eq!(read.moments[1].kind, "combo");
}

#[test]
fn times_are_kept_to_the_microsecond() {
    assert_eq!(to_us(1.234_567_4), 1.234_567);
    assert_eq!(to_us(-0.000_000_6), -0.000_001);
    assert_eq!(to_us(f64::NAN), 0.0);
    let mut log = sample();
    log.lines[0].start = 1.000_000_4;
    let read = AnnouncerLog::unpack(&log.pack()).unwrap();
    assert_eq!(read.lines[0].start, 1.0);
}

/// A record may come from anywhere (an imported file): a string repeated
/// by every moment stays short, and a take's path in its pack.
#[test]
fn a_log_made_to_fill_the_memory_or_leave_the_pack_is_none() {
    let mut log = sample();
    log.moments[0].kind = "k".repeat(MAX_STRING);
    assert_eq!(AnnouncerLog::unpack(&log.pack()), Some(log.clone()));
    log.moments[0].kind.push('k');
    assert_eq!(AnnouncerLog::unpack(&log.pack()), None);
    for path in [
        "../a.mp3",
        "a/../../b.mp3",
        "/etc/a.mp3",
        "a//b.mp3",
        "./a.mp3",
        "",
    ] {
        let mut log = sample();
        log.lines[0].take.path = path.into();
        assert_eq!(AnnouncerLog::unpack(&log.pack()), None, "{path}");
    }
    let mut log = sample();
    log.lines[0].take.path = "ja/gameplay ready/a..b (1).mp3".into();
    assert!(AnnouncerLog::unpack(&log.pack()).is_some());
}

/// Review 5, F2: what a log makes of its strings is bounded, each use
/// of one counted, kinds, lines and takes' paths alike (each take its
/// path again): a short string
/// named by every moment makes no more than the budget, whatever its
/// pack's size. The bound is shown with a small budget; the real one is
/// far above what a play makes.
#[test]
fn a_log_makes_no_more_text_of_its_strings_than_its_budget() {
    let log = sample();
    let packed = log.pack();
    let made = |log: &AnnouncerLog| -> usize {
        log.rules.len()
            + log.announcer.id.len()
            + log.announcer.choice.len()
            + log
                .moments
                .iter()
                .map(|m| {
                    m.kind.len()
                        + m.class.map_or(0, |c| class_name(c).len())
                        + m.sense.map_or(0, |c| sense_name(c).len())
                        + m.line.as_ref().map_or(0, String::len)
                })
                .sum::<usize>()
            + log
                .lines
                .iter()
                .map(|l| l.line.len() + l.take.path.len())
                .sum::<usize>()
            + log
                .results
                .iter()
                .map(|l| l.line.len() + l.take.path.len())
                .sum::<usize>()
    };
    let text = made(&log);
    assert!(text < MAX_TEXT / 1000, "a play's log makes {text}");
    // The text of its strings: exactly within it reads, a byte short not.
    let exact = (0..=text * 2)
        .find(|&b| AnnouncerLog::unpack_within(&packed, b).is_some())
        .unwrap();
    assert_eq!(
        AnnouncerLog::unpack_within(&packed, exact),
        Some(log.clone())
    );
    assert_eq!(AnnouncerLog::unpack_within(&packed, exact - 1), None);
    // A string named again and again: refused past the budget, the pack
    // small.
    let mut many = sample();
    let first = many.moments[0].clone();
    many.moments = (0..64)
        .map(|_| LogMoment {
            kind: "k".repeat(64),
            line: Some("k".repeat(64)),
            ..first.clone()
        })
        .collect();
    many.lines.clear();
    many.results.clear();
    let packed = many.pack();
    assert!(packed.len() < 1024, "{}", packed.len());
    let need = made(&many);
    assert!(need > 64 * 128, "{need}");
    assert_eq!(AnnouncerLog::unpack_within(&packed, 64 * 128), None);
    assert!(AnnouncerLog::unpack_within(&packed, need * 2).is_some());
}

/// A varint as the pack writes it, for logs written by hand.
fn varint_into(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

/// Review 5, F2, at the real sizes: a log within [`MAX_PACKED`] holding
/// one string of [`MAX_STRING`] named by some 65,000 moments made some
/// 130 MiB of text, 500 times its size; it is none.
#[test]
fn a_log_cannot_make_far_more_text_than_it_holds() {
    let mut out = Vec::new();
    varint_into(&mut out, 2); // version
    out.extend_from_slice(&[0; 8]); // seed
    varint_into(&mut out, 1); // one string
    varint_into(&mut out, MAX_STRING as u64);
    out.extend(std::iter::repeat_n(b'k', MAX_STRING));
    varint_into(&mut out, 0); // rules
    varint_into(&mut out, 0); // announcer id
    varint_into(&mut out, 0); // choice
    varint_into(&mut out, 0); // no takes
    let header = out.len();
    // Each moment: at +0, kind 0, flags 16 (a line), line 0 = 4 bytes;
    // then no lines and no results (2 bytes), all within MAX_PACKED.
    let n = (MAX_PACKED - header - 3 - 2) / 4;
    varint_into(&mut out, n as u64);
    for _ in 0..n {
        out.extend_from_slice(&[0, 0, 16, 0]);
    }
    varint_into(&mut out, 0); // lines
    varint_into(&mut out, 0); // results
    assert!(out.len() <= MAX_PACKED, "{}", out.len());
    let made: usize = AnnouncerLog::unpack(&out).map_or(0, |log| {
        log.moments
            .iter()
            .map(|m| m.kind.len() + m.line.as_ref().map_or(0, String::len))
            .sum()
    });
    assert!(
        made <= 8 * MAX_PACKED,
        "a {} byte log made {made} bytes of text",
        out.len()
    );
}

/// Counts the comparisons made between [`Counted`]s.
static COMPARED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A take's number, its comparisons counted.
#[derive(Clone, Debug)]
struct Counted(u32);

impl std::hash::Hash for Counted {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0.hash(h);
    }
}

impl PartialEq for Counted {
    fn eq(&self, other: &Counted) -> bool {
        COMPARED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.0 == other.0
    }
}

impl Eq for Counted {}

/// A crafted log can hold some 130,000 distinct takes (round S3b): each
/// kept once, in the order first said, at a cost of a look or so a take
/// (comparisons counted, not time: a list searched would make some 8.5
/// billion).
#[test]
fn many_distinct_takes_cost_a_look_each() {
    const N: u32 = 130_000;
    COMPARED.store(0, std::sync::atomic::Ordering::Relaxed);
    let items = (0..N).chain(0..N).chain([7, 7]).map(Counted);
    let kept = first_of_each(items);
    assert_eq!(kept.len(), N as usize);
    assert!(kept.iter().enumerate().all(|(i, c)| c.0 == i as u32));
    let compared = COMPARED.load(std::sync::atomic::Ordering::Relaxed);
    assert!(compared <= 4 * N as usize, "{compared}");
    // The log's own: every take of its lines, once each.
    let mut log = sample();
    let line = log.lines[0].clone();
    log.lines = (0..N)
        .chain(0..N)
        .map(|n| LogLine {
            take: TakeId {
                path: format!("ready/{n}.ogg"),
                hash: u128::from(n),
            },
            ..line.clone()
        })
        .collect();
    let takes = log.takes();
    assert_eq!(takes.len(), N as usize);
    assert_eq!(takes[12_345].1.path, "ready/12345.ogg");
}
