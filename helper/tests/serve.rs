//! What the helper refuses, whoever asks.

use janitor_core::model::ProgramId;
use janitor_core::run::RestorePoint;
use janitor_helper::order::{read, write, Answer, Chore, Keeping, Order, Refusal};
use janitor_helper::serve::{serve, Life, Work};
use janitor_removal::flow::Job;
use janitor_removal::process::Look;
use std::cell::RefCell;
use std::io::{Cursor, Read, Write};
use std::time::Duration;

#[derive(Default)]
struct Seen(RefCell<Vec<String>>);

struct Busy;

impl Job for Busy {
    fn look(&mut self) -> Look {
        Look { running: true, idle: Duration::from_secs(3), window: true }
    }
    fn exit_code(&self) -> Option<u32> {
        None
    }
    fn show(&self) -> bool {
        true
    }
    fn end(&mut self) {}
}

impl Work for Seen {
    fn remove(&self, id: &ProgramId) -> Result<Box<dyn Job>, Refusal> {
        self.0.borrow_mut().push(id.to_string());
        Ok(Box::new(Busy))
    }
    fn window(&self, id: &ProgramId) -> Result<Box<dyn Job>, Refusal> {
        self.0.borrow_mut().push(format!("window {id}"));
        Ok(Box::new(Busy))
    }
    fn update(&self, id: &str) -> Result<Box<dyn Job>, Refusal> {
        self.0.borrow_mut().push(format!("update {id}"));
        Ok(Box::new(Busy))
    }
    fn install(&self, id: &str) -> Result<Box<dyn Job>, Refusal> {
        self.0.borrow_mut().push(format!("install {id}"));
        Ok(Box::new(Busy))
    }
    fn choco(&self, what: Chore, name: &str) -> Result<Box<dyn Job>, Refusal> {
        self.0.borrow_mut().push(format!("{what:?} {name}"));
        Ok(Box::new(Busy))
    }
    fn free(&self, id: &ProgramId) -> bool {
        self.0.borrow_mut().push(format!("free {id}"));
        true
    }
    fn keep(&self, backup: i64, what: &Keeping) -> Result<(), String> {
        self.0.borrow_mut().push(format!("{backup} {what:?}"));
        if matches!(what, Keeping::PutBack { .. }) { Err("taken".into()) } else { Ok(()) }
    }
    fn point(&self) -> RestorePoint {
        RestorePoint::Exists
    }
}

/// Orders on one side, answers on the other.
struct Line(Cursor<Vec<u8>>, Vec<u8>);

impl Read for Line {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buffer)
    }
}
impl Write for Line {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.1.write(data)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn talk(life: &Life, bytes: Vec<u8>) -> (Vec<Answer>, Vec<String>) {
    let (seen, mut line) = (Seen::default(), Line(Cursor::new(bytes), Vec::new()));
    let _ = serve(&mut line, &seen, life);
    let mut answers = Cursor::new(line.1);
    let answers = std::iter::from_fn(|| read(&mut answers).ok()).collect();
    (answers, seen.0.into_inner())
}

fn orders(orders: &[Order]) -> Vec<u8> {
    let mut bytes = Vec::new();
    orders.iter().for_each(|o| write(&mut bytes, o).unwrap());
    bytes
}

fn long() -> Life {
    Life::new(Duration::from_secs(900), Duration::from_secs(9000))
}

fn remove(id: &str) -> Order {
    Order::Remove { id: id.into() }
}

fn update(id: &str) -> Order {
    Order::Update { id: id.into() }
}

fn window(id: &str) -> Order {
    Order::Window { id: id.into() }
}

fn install(id: &str) -> Order {
    Order::Install { id: id.into() }
}

#[test]
fn does_what_it_knows() {
    let (answers, seen) =
        talk(&long(), orders(&[Order::Begin, remove("hklm64:{A}"), Order::Look, Order::Show, Order::Stop, Order::End]));
    assert!(matches!(answers[2], Answer::Look { running: true, idle_ms: 3000, window: true, code: None, live: None, said: None }));
    assert_eq!(answers.len(), 6);
    assert!(!answers.iter().any(|a| matches!(a, Answer::Refused { .. })));
    assert_eq!(seen, ["hklm64:{A}"]);
    let (_, seen) = talk(&long(), orders(&[Order::Begin, window("hklm64:{A}")]));
    assert_eq!(seen, ["window hklm64:{A}"]);
    let (_, seen) = talk(&long(), orders(&[Order::Begin, update("Git.Git")]));
    assert_eq!(seen, ["update Git.Git"]);
    let (_, seen) = talk(&long(), orders(&[Order::Begin, install("Git.Git")]));
    assert_eq!(seen, ["install Git.Git"]);
}

#[test]
fn wrong_ids_never_reach_the_work() {
    let bad = [
        "", "Git", "hkcu:Own", "store:App", "hklm64:", r"hklm64:A\B", r"hklm64:..\..\Run", "hklm64:A\0B", "hklm:A",
        r"C:\Windows\System32\cmd.exe",
    ];
    for id in bad {
        let (answers, seen) = talk(&long(), orders(&[Order::Begin, remove(id), window(id)]));
        assert!(answers[1..].iter().all(|a| matches!(a, Answer::Refused { why: Refusal::Invalid })), "{id}");
        assert!(answers.len() == 3 && seen.is_empty(), "{id}");
    }
    for id in ["", "--all", "A B", "A\"B", "A|B", "A/B", r"C:\a.exe", "store:9NBLGGH4NNS1", "npm:cowsay"] {
        let (answers, seen) = talk(&long(), orders(&[Order::Begin, update(id), install(id)]));
        assert!(answers[1..].iter().all(|a| matches!(a, Answer::Refused { why: Refusal::Invalid })), "{id}");
        assert!(answers.len() == 3 && seen.is_empty(), "{id}");
    }
}

/// Its packages are scripts that run with all rights, so nothing but a plain name gets through.
#[test]
fn chocolatey_takes_the_name_of_a_package_and_nothing_else() {
    let choco = |what: Chore, name: &str| Order::Choco { what, name: name.into() };
    for (what, seen) in [(Chore::Install, "Install 7zip.install"), (Chore::Update, "Update 7zip.install"), (Chore::Remove, "Remove 7zip.install")] {
        assert_eq!(talk(&long(), orders(&[Order::Begin, choco(what, "7zip.install")])).1, [seen]);
    }
    let bad = [
        "", "-y", "--source=x", "a b", "a&calc", "a%PATH%", "a\"b", "a;b", r"..\x", r"C:\x.nupkg", "x.nupkg", "packages.config", "all",
        "https://x.y/z", "choco:git",
    ];
    for name in bad {
        for what in [Chore::Install, Chore::Update, Chore::Remove] {
            let (answers, seen) = talk(&long(), orders(&[Order::Begin, choco(what, name)]));
            assert!(matches!(answers[1], Answer::Refused { why: Refusal::Invalid }) && seen.is_empty(), "{what:?} {name}");
        }
    }
    // Nobody could take its packages away any more afterwards.
    let (answers, seen) = talk(&long(), orders(&[Order::Begin, choco(Chore::Remove, "Chocolatey")]));
    assert!(matches!(answers[1], Answer::Refused { why: Refusal::Invalid }) && seen.is_empty());
    let (answers, _) = talk(&long(), orders(&[choco(Chore::Install, "git"), Order::Begin, remove("hklm64:B"), choco(Chore::Install, "git")]));
    assert!(matches!(answers[0], Answer::Refused { why: Refusal::Late }) && matches!(answers[3], Answer::Refused { why: Refusal::Busy }));
}

/// It only gets to know which program. Where that lies and what is loaded it finds out itself.
#[test]
fn making_room_takes_the_key_of_a_program_and_nothing_else() {
    let free = |id: &str| Order::Free { id: id.into() };
    let (answers, seen) = talk(&long(), orders(&[Order::Begin, free("hklm64:OBS Studio")]));
    assert_eq!((answers.last(), seen.as_slice()), (Some(&Answer::Freed { yes: true }), &["free hklm64:OBS Studio".to_string()][..]));
    for id in ["", "hkcu:Own", "OBSProject.OBSStudio", r"hklm64:A\B", r"C:\Windows"] {
        let (answers, seen) = talk(&long(), orders(&[Order::Begin, free(id)]));
        assert!(matches!(answers[1], Answer::Refused { why: Refusal::Invalid }) && seen.is_empty(), "{id}");
    }
    let (answers, _) = talk(&long(), orders(&[free("hklm64:A"), Order::Begin, remove("hklm64:B"), free("hklm64:A")]));
    assert!(matches!(answers[0], Answer::Refused { why: Refusal::Late }) && matches!(answers[3], Answer::Refused { why: Refusal::Busy }));
}

fn keep(backup: i64, what: Keeping) -> Order {
    Order::Keep { backup, what }
}

#[test]
fn leftovers_are_named_and_never_shown_the_way_to() {
    let (id, find) = (|| "hklm64:A".to_string(), || "0123456789abcdef".to_string());
    let good = [
        keep(5, Keeping::Remember { id: id() }),
        keep(5, Keeping::PutAway { id: id(), find: find() }),
        keep(5, Keeping::ClearEntry { id: id() }),
        keep(5, Keeping::Forget),
        keep(5, Keeping::PutBack { number: 3 }),
        Order::Point,
    ];
    let (answers, seen) = talk(&long(), orders(&[&[Order::Begin][..], &good].concat()));
    assert!(answers[1..5].iter().all(|a| *a == Answer::Done), "{answers:?}");
    assert_eq!(answers[5], Answer::Stays { why: "taken".into() });
    assert_eq!(answers[6], Answer::Point { point: RestorePoint::Exists });
    assert_eq!(seen.len(), 5);

    let mut bad = vec![keep(0, Keeping::Forget), keep(-5, Keeping::PutBack { number: 1 })];
    for id in ["", "hkcu:Own", "store:App", r"hklm64:A\B", r"C:\Windows"] {
        let id = || id.to_string();
        bad.push(keep(5, Keeping::Remember { id: id() }));
        bad.push(keep(5, Keeping::ClearEntry { id: id() }));
        bad.push(keep(5, Keeping::PutAway { id: id(), find: find() }));
    }
    for find in ["", r"C:\Windows", "0123456789abcdeg", "0123456789abcdef0"] {
        bad.push(keep(5, Keeping::PutAway { id: id(), find: find.into() }));
    }
    for order in bad {
        let (answers, seen) = talk(&long(), orders(&[Order::Begin, order.clone()]));
        assert!(matches!(answers[1], Answer::Refused { why: Refusal::Invalid }), "{order:?}");
        assert!(seen.is_empty(), "{order:?}");
    }

    // Not outside of a run, and not while an uninstaller works.
    let (answers, seen) = talk(&long(), orders(&good));
    assert!(answers.iter().all(|a| matches!(a, Answer::Refused { why: Refusal::Late })) && seen.is_empty());
    let (answers, seen) = talk(&long(), orders(&[&[Order::Begin, remove("hklm64:B")][..], &good].concat()));
    assert!(answers[2..].iter().all(|a| matches!(a, Answer::Refused { why: Refusal::Busy })));
    assert_eq!(seen, ["hklm64:B"]);
}

#[test]
fn nothing_starts_outside_a_run_or_too_late() {
    let (answers, seen) = talk(&long(), orders(&[install("Git.Git"), remove("hklm64:A"), Order::Begin, Order::End, remove("hklm64:A"), install("Git.Git")]));
    let late = |i: usize| matches!(answers[i], Answer::Refused { why: Refusal::Late });
    assert!([0, 1, 4, 5].into_iter().all(late));
    assert!(seen.is_empty());

    let life = Life::new(Duration::ZERO, Duration::from_secs(900));
    assert!(life.over());
    let (answers, seen) = talk(&life, orders(&[Order::Begin, remove("hklm64:A")]));
    assert!(answers.iter().all(|a| matches!(a, Answer::Refused { why: Refusal::Late })) && answers.len() == 2);
    assert!(seen.is_empty());
}

#[test]
fn the_time_stands_still_during_a_run() {
    let life = Life::new(Duration::from_millis(30), Duration::from_secs(900));
    assert!(life.begin());
    std::thread::sleep(Duration::from_millis(60));
    assert!(!life.over());
    life.end();
    assert!(!life.over());
    std::thread::sleep(Duration::from_millis(60));
    assert!(life.over() && !life.begin());
}

#[test]
fn one_after_the_other() {
    let (answers, seen) = talk(&long(), orders(&[Order::Begin, remove("hklm64:A"), remove("hklm64:B"), install("Git.Git")]));
    assert!(answers[2..].iter().all(|a| matches!(a, Answer::Refused { why: Refusal::Busy })) && answers.len() == 4);
    assert_eq!(seen, ["hklm64:A"]);
}

/// Many installers start their program at the end. That must not hold up the rest.
#[test]
fn what_stays_behind_holds_up_nobody() {
    let life = long();
    let (answers, seen) = talk(&life, orders(&[Order::Begin, remove("hklm64:A"), Order::LetGo, remove("hklm64:B")]));
    assert!(!answers.iter().any(|a| matches!(a, Answer::Refused { .. })));
    assert_eq!(seen, ["hklm64:A", "hklm64:B"]);
    // Both still run when the line breaks, and need their files.
    assert!(life.leaves());
    let life = long();
    talk(&life, orders(&[Order::Begin, Order::End]));
    assert!(!life.leaves());
}

/// A run without an end does not keep the rights for good.
#[test]
fn a_run_cannot_last_for_ever() {
    let life = Life::new(Duration::from_secs(900), Duration::from_millis(30));
    assert!(life.begin());
    std::thread::sleep(Duration::from_millis(60));
    let (answers, seen) = talk(&life, orders(&[remove("hklm64:A"), update("Git.Git"), install("Git.Git")]));
    assert!(answers.iter().all(|a| matches!(a, Answer::Refused { why: Refusal::Late })) && answers.len() == 3);
    assert!(seen.is_empty());
    life.end();
    assert!(life.over());
}

#[test]
fn anything_else_ends_the_connection() {
    let framed = |text: &str| [&(text.len() as u32).to_le_bytes(), text.as_bytes()].concat();
    let bad = [
        framed(r#"{"order":"run","file":"C:\\Windows\\System32\\cmd.exe"}"#),
        framed(r#"{"order":"remove","id":"hklm64:A","arguments":"/x"}"#),
        framed(r#"{"order":"update","id":"Git.Git","location":"C:\\x"}"#),
        framed(r#"{"order":"update","id":"Git.Git","kind":"install"}"#),
        framed(r#"{"order":"install","id":"Git.Git","source":"other"}"#),
        framed(r#"{"order":"install","id":"Git.Git","override":"/x"}"#),
        framed(r#"{"order":"keep","backup":5,"what":{"putAway":{"id":"hklm64:A","find":"0123456789abcdef","path":"C:\\x"}}}"#),
        framed(r#"{"order":"free","id":"hklm64:A","path":"C:\\x"}"#),
        framed(r#"{"order":"choco","what":"install","name":"git","source":"https://x.y"}"#),
        framed(r#"{"order":"choco","what":"config","name":"git"}"#),
        framed(r#"{"order":"keep","backup":5,"what":{"delete":{"path":"C:\\x"}}}"#),
        framed("nonsense"),
        u32::MAX.to_le_bytes().to_vec(),
        vec![1],
    ];
    for bytes in bad {
        let after = [orders(&[Order::Begin]), bytes, orders(&[remove("hklm64:A")])].concat();
        let (answers, seen) = talk(&long(), after);
        assert_eq!(answers.len(), 1);
        assert!(seen.is_empty());
    }
}
