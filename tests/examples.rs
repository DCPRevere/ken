//! Runs every example and every failure case through the ken binary.
//!
//! `cargo test` runs the fast set (a few seconds). `cargo test -- --ignored` runs the
//! slow set: the heaviest examples, the engines compared at larger sizes, and every
//! story checked again with the replay cache off.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Examples too slow for the fast set (seconds each); `slow_examples_pass` runs them.
const SLOW: &[&str] = &["second_hand.ken", "two_bells.ken"];

/// Run `f` on every item, spread over the machine's cores.
fn par<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Vec<std::sync::Mutex<Option<R>>> = items.iter().map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|sc| {
        for _ in 0..n.min(items.len().max(1)) {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if i >= items.len() {
                    break;
                }
                *out[i].lock().unwrap() = Some(f(&items[i]));
            });
        }
    });
    out.into_iter().map(|m| m.into_inner().unwrap().unwrap()).collect()
}

fn kens_in(dir: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().map(|x| x == "ken") == Some(true))
        .collect();
    v.sort();
    v
}

fn is_slow(p: &Path) -> bool {
    SLOW.iter().any(|s| p.file_name().unwrap() == *s)
}

fn run(path: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("check")
        .arg(path)
        .output()
        .expect("run ken");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr),
    )
}

fn example_passes(p: &Path) {
    let (ok, out) = run(p);
    {
        if p.file_name().unwrap() == "bootstrap.ken" {
            assert!(
                !ok && out.contains("bootstrap paradox"),
                "{}:\n{}",
                p.display(),
                out
            );
        } else {
            assert!(ok && out.contains(" 0 failed"), "{}:\n{}", p.display(), out);
        }
    }
}

#[test]
fn examples_pass() {
    let fast: Vec<PathBuf> = kens_in("examples").into_iter().filter(|p| !is_slow(p)).collect();
    par(&fast, |p| example_passes(p));
}

#[test]
#[ignore]
fn slow_examples_pass() {
    let slow: Vec<PathBuf> = kens_in("examples").into_iter().filter(|p| is_slow(p)).collect();
    assert_eq!(slow.len(), SLOW.len(), "a SLOW example is missing");
    par(&slow, |p| example_passes(p));
}

/// The replay cache is an optimisation only: every story reads the same without it.
#[test]
#[ignore]
fn replay_cache_changes_nothing() {
    let mut all = kens_in("examples");
    all.extend(kens_in("tests/fail"));
    par(&all, |p| {
        let with = Command::new(env!("CARGO_BIN_EXE_ken")).arg("check").arg(p).output().unwrap();
        let without = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("check")
            .arg(p)
            .env("KEN_NOCACHE", "1")
            .output()
            .unwrap();
        assert_eq!(with.stdout, without.stdout, "{}: the replay cache changed the result", p.display());
        assert_eq!(with.stderr, without.stderr, "{}", p.display());
    });
}

#[test]
fn failures_are_caught() {
    // (kens_in skips the lib/ folder of libraries the tests use)
    par(&kens_in("tests/fail"), |p| {
        let src = std::fs::read_to_string(p).unwrap();
        let first = src.lines().next().unwrap_or("");
        let (ok, out) = run(&p);
        if first.starts_with("# expect-ok") {
            assert!(
                ok && out.contains(" 0 failed"),
                "{} should pass:\n{}",
                p.display(),
                out
            );
        } else if let Some(want) = first.strip_prefix("# expect-warning:") {
            let want = want.trim();
            assert!(ok && out.contains(" 0 failed"), "{} should pass:\n{}", p.display(), out);
            assert!(out.contains(want), "{}: wanted warning `{}` in:\n{}", p.display(), want, out);
        } else {
            let want = first.trim_start_matches("# expect-error:").trim();
            assert!(!ok, "{} should fail:\n{}", p.display(), out);
            assert!(
                out.contains(want),
                "{}: wanted `{}` in:\n{}",
                p.display(),
                want,
                out
            );
        }
    });
}

#[test]
fn blue_eyes_other_sizes() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/blue_eyes.ken");
    for (n, b) in [(1, 1), (3, 1), (4, 2), (6, 4), (7, 7)] {
        let out = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("check")
            .arg(&p)
            .arg("--given")
            .arg(format!("n={},b={}", n, b))
            .output()
            .unwrap();
        let s = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success() && s.contains(" 0 failed"),
            "n={} b={}:\n{}",
            n,
            b,
            s
        );
    }
}

fn output(path: &Path, engine: &str, given: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_ken"))
        .args(["check", "-q", "--engine", engine, "--given", given])
        .arg(path)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// The symbolic engine must agree exactly with the explicit one.
#[test]
fn engines_agree() {
    engines_agree_upto(1..=4);
}

#[test]
#[ignore]
fn engines_agree_larger() {
    engines_agree_upto(5..=7);
}

fn engines_agree_upto(sizes: std::ops::RangeInclusive<usize>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files = [
        "tests/fail/blue_eyes_scale.ken",
        "examples/blue_eyes.ken",
        "examples/blue_eyes_no_guru.ken",
        "tests/fail/blue_eyes_nights.ken",
        "tests/fail/blue_eyes_too_early.ken",
    ];
    let mut cases = vec![];
    for f in files {
        for n in sizes.clone() {
            for b in 0..=n {
                cases.push((f, format!("n={},b={}", n, b)));
            }
        }
    }
    par(&cases, |(f, g)| {
        let p = root.join(f);
        let x = output(&p, "explicit", g);
        let s = output(&p, "symbolic", g);
        assert_eq!(x, s, "{} with {}: engines disagree", f, g);
    });
}

fn run_with(path: &Path, given: &str, envs: &[(&str, &str)]) -> (bool, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ken"));
    c.args(["check", "-q", "--engine", "symbolic", "--given", given])
        .arg(path);
    for (k, v) in envs {
        c.env(k, v);
    }
    let out = c.output().unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).to_string(),
    )
}

/// Exact Blue Eyes behaviour at sizes far beyond the explicit engine.
#[test]
fn blue_eyes_at_scale() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fail/blue_eyes_scale.ken");
    let cases = [
        (50, 1),
        (50, 2),
        (50, 50),
        (120, 37),
        (200, 1),
        (200, 100),
        (200, 199),
        (200, 200),
    ];
    par(&cases, |&(n, b)| {
        let (ok, out) = run_with(&p, &format!("n={},b={}", n, b), &[]);
        assert!(ok && out.contains(" 0 failed"), "n={} b={}:\n{}", n, b, out);
    });
}

/// The symbolic shortcuts must agree with the general symbolic path.
#[test]
fn shortcuts_agree_with_general_path() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for f in [
        "tests/fail/blue_eyes_scale.ken",
        "examples/blue_eyes_no_guru.ken",
        "tests/fail/blue_eyes_too_early.ken",
    ] {
        let p = root.join(f);
        let sizes = [(9, 0), (12, 1), (12, 5), (16, 16), (24, 9), (30, 15)];
        par(&sizes, |&(n, b)| {
            let g = format!("n={},b={}", n, b);
            let fast = run_with(&p, &g, &[]);
            let slow = run_with(&p, &g, &[("KEN_NO_SHORTCUTS", "1")]);
            assert_eq!(fast, slow, "{} with {}", f, g);
        });
    }
}

fn ken(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ken")).current_dir(env!("CARGO_MANIFEST_DIR")).args(args).output().expect("run ken");
    (out.status.success(), String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr))
}

#[test]
fn questions() {
    // why: the lie is the one source Othello's belief can't do without
    let (ok, out) = ken(&["why", "examples/othello.ken", "e6", "Othello believes affair"]);
    assert!(ok, "{}", out);
    assert!(out.lines().any(|l| l.contains("tell(Iago, Othello, affair)") && l.contains("(needed")), "{}", out);
    // who
    let (ok, out) = ken(&["who", "examples/othello.ken", "e5", "holder = Cassio"]);
    assert!(ok && out.contains("Othello") && out.contains("knows it") && out.contains("believes the opposite, wrongly"), "{}", out);
    // what if
    let (ok, out) = ken(&["whatif", "examples/defender.ken", "--move", "e3", "--after", "e4"]);
    assert!(ok && out.contains("+ error [Tale @ e3]: this happens because `A believes plotting(B)`"), "{}", out);
    // timeline
    let (ok, out) = ken(&["timeline", "examples/defender.ken"]);
    assert!(ok && out.contains("Reading (about Tale) — good(B)") && out.contains("false!"), "{}", out);
}

#[test]
fn suggest_finds_a_fix() {
    let dir = std::env::temp_dir().join(format!("ken-suggest-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("s.ken");
    std::fs::write(
        &f,
        "agent Ann, Ben\nfact treasure: bool\naction wait(x: Agent)\n  seen by: x\ntimeline:\n  start:\n    treasure = true\n    seen by: Ann\n    seen by: Ben hiding treasure\n  e1: wait(Ann)\n  e2: wait(Ben)\nexpect at e2:\n  Ben knows treasure\n",
    )
    .unwrap();
    let (ok, out) = ken(&["suggest", f.to_str().unwrap()]);
    assert!(ok && out.contains("tell(Ann, Ben, treasure)"), "{}", out);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn mind_of_a_character() {
    // Sally doesn't see the marble move
    let (ok, out) = ken(&["mind", "examples/sally_anne.ken", "Sally"]);
    assert!(ok && out.contains("2: put(Anne, box) (Sally didn't see it)") && out.contains("still thinks marble = basket, but it is now box"), "{}", out);
    // the full picture at one point: Capitaine thinks his secret is safe, and Aubrey knows
    let (ok, out) = ken(&["mind", "examples/master_and_commander.ken", "Capitaine", "--at", "r3"]);
    assert!(ok && out.contains("Aubrey is unsure of captain (wrongly: Aubrey believes captain = Capitaine)"), "{}", out);
    // a reader of a tale
    let (ok, out) = ken(&["mind", "examples/defender.ken", "Reader"]);
    assert!(ok && out.contains("now believes Tale: good(B) = false (wrongly)"), "{}", out);
    let (ok, out) = ken(&["mind", "examples/sally_anne.ken", "Nobody"]);
    assert!(!ok && out.contains("no agent 'Nobody'"), "{}", out);
}

#[test]
fn limits_of_a_character() {
    // the commands run at once; each check follows
    let runs: Vec<&[&str]> = vec![
        &["limits", "tests/fail/limits.ken", "Alice", "--at", "tue"],
        &["limits", "tests/fail/limits.ken", "Dan"],
        &["limits", "examples/expanse.ken", "Holden"],
        &["limits", "examples/ice_and_fire.ken", "Sansa"],
        &["limits", "tests/fail/limits.ken", "Carol", "--at", "wed", "--json"],
    ];
    let outs = par(&runs, |a| ken(a));
    // on Tuesday Alice must know she met Bob, and cannot know he met Mallory
    let (ok, out) = &outs[0];
    let ok = *ok;
    assert!(ok && out.contains("must know:\n    met(Alice, Bob)"), "{}", out);
    assert!(out.contains("cannot know, and believes the opposite:\n    met(Bob, Mallory)"), "{}", out);
    // Dan can't know what Bob concluded until Bob says it
    let (ok, out) = &outs[1];
    let ok = *ok;
    assert!(ok && out.contains("Bob believes rich(Dan) (wrongly)  misled at thu · knows at fri"), "{}", out);
    // the Expanse: Holden carries the proof he can't read
    let (ok, out) = &outs[2];
    let ok = *ok;
    assert!(ok && out.contains("earth_built") && out.contains("cannot start..lw18 · knows from lw19"), "{}", out);
    // Ice and Fire: Sansa learns Littlefinger lies, and loses the story he told her
    let (ok, out) = &outs[3];
    let ok = *ok;
    assert!(ok && out.contains("joffrey_killer = olenna                           misled s6..s7 · knows s8..s13 · could from s14"), "{}", out);
    let (ok, out) = &outs[4];
    let ok = *ok;
    assert!(ok && out.contains("{\"fact\":\"Bob knows met(Bob, Mallory)\",\"about\":\"Bob\",\"status\":\"knows\"}"), "{}", out);
}

#[test]
fn json_output() {
    let (ok, out) = ken(&["check", "examples/sally_anne.ken", "--json"]);
    assert!(ok && out.starts_with('{') && out.contains("\"ok\":true") && out.contains("\"diagnostics\":["), "{}", out);
    let (ok, out) = ken(&["check", "tests/fail/reason_not_believed.ken", "--json"]);
    assert!(!ok && out.contains("\"level\":\"error\"") && out.contains("\"ok\":false"), "{}", out);
    let (ok, out) = ken(&["mind", "examples/sally_anne.ken", "Sally", "--at", "2", "--json"]);
    assert!(ok && out.contains("\"wrong\":[{\"fact\":\"marble\",\"believes\":\"basket\",\"truth\":\"box\"}]"), "{}", out);
    let (ok, out) = ken(&["who", "examples/othello.ken", "e5", "holder = Cassio", "--json"]);
    assert!(ok && out.starts_with("{\"text\":"), "{}", out);
    let (ok, out) = ken(&["timeline", "examples/sally_anne.ken", "--json"]);
    assert!(ok && out.starts_with("{\"facts\":[") && out.contains("\"kind\":\"wrong\""), "{}", out);
    let (ok, out) = ken(&["mind", "examples/sally_anne.ken", "Sally", "--at", "e9", "--json"]);
    assert!(!ok && out.starts_with("{\"error\":"), "{}", out);
}

/// A scratch directory for one test, emptied first.
fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ken-test-{}-{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn init_starts_a_story_that_checks() {
    let d = scratch("init");
    let f = d.join("s.ken");
    let f = f.to_str().unwrap();
    let (ok, out) = ken(&["init", f]);
    assert!(ok && out.contains("wrote"), "{}", out);
    let (ok, out) = ken(&["check", f]);
    assert!(ok && out.contains("3 expectation(s) hold, 0 failed; 0 error(s)"), "{}", out);
    // never overwrites
    let (ok, out) = ken(&["init", f]);
    assert!(!ok && out.contains("already exists"), "{}", out);
}

#[test]
fn reader_follows_the_telling() {
    let d = scratch("reader");
    let f = d.join("s.ken");
    let f = f.to_str().unwrap();
    ken(&["init", f]);
    let (ok, out) = ken(&["reader", f]);
    // told through Cat, who hears Bob's lie; then through Ann, who has the key
    assert!(ok && out.contains("has_key(Ann)     fooled at ch1 · knows at ch2"), "{}", out);
    assert!(out.contains("(a twist: the reader was led to believe otherwise)"), "{}", out);
    assert!(out.contains("Not known to the reader at the end:\n  not honest(Bob) (open)"), "{}", out);
    let (ok, out) = ken(&["reader", f, "--at", "ch1"]);
    assert!(ok && out.contains("the reader is fooled about:\n    has_key(Ann)"), "{}", out);
    let (ok, out) = ken(&["reader", "examples/sally_anne.ken"]);
    assert!(!ok && out.contains("no `telling:`"), "{}", out);
}

#[test]
#[ignore]
fn reader_of_ice_and_fire() {
    let (ok, out) = ken(&["reader", "examples/ice_and_fire.ken"]);
    assert!(ok, "{}", out);
    // Littlefinger's dagger story fools the reader until Tyrion's chapter
    assert!(out.contains("catspaw_sender = joffrey     unaware at catelyn1 · fooled ned1..catelyn4 · knows from tyrion2"), "{}", out);
    assert!(out.contains("jon_targaryen                unaware throughout"), "{}", out);
    assert!(out.contains("renly_slayer = shadow        from catelyn3"), "{}", out);
}

#[test]
fn how_finds_an_event() {
    let d = scratch("how");
    let f = d.join("s.ken");
    let f = f.to_str().unwrap();
    ken(&["init", f]);
    let (ok, out) = ken(&["how", f, "Bob knows has_key(Ann)", "--by", "e3"]);
    assert!(ok && out.contains("just before e3") && out.contains("  tell(Ann, Bob, has_key(Ann))"), "{}", out);
    let (ok, out) = ken(&["how", f, "Cat knows has_key(Ann)"]);
    assert!(ok && out.contains("already holds at the end"), "{}", out);
}

#[test]
fn fmt_keeps_meaning_and_settles() {
    let d = scratch("fmt");
    let mut files = vec![];
    for p in kens_in("examples").into_iter().chain(kens_in("tests/fail")) {
        let to = d.join(p.file_name().unwrap());
        std::fs::copy(&p, &to).unwrap();
        files.push(to.to_str().unwrap().to_string());
    }
    let mut args = vec!["fmt"];
    args.extend(files.iter().map(|s| s.as_str()));
    let (ok, out) = ken(&args);
    assert!(ok && !out.contains("error"), "{}", out);
    args.push("--check");
    let (ok, out) = ken(&args);
    assert!(ok && out.is_empty(), "a second pass changed something:\n{}", out);
    // a messy file is tidied
    let m = d.join("messy.ken");
    std::fs::write(&m, "agent Ann,Bob   \n\n\n\nfact lit: bool = false\naction light(x: Agent)\n  effect: lit = true\n  seen by:   everyone\ntimeline:\n  e1: light(Ann) # first\n").unwrap();
    let m = m.to_str().unwrap();
    let (ok, _) = ken(&["fmt", m, "--check"]);
    assert!(!ok);
    ken(&["fmt", m]);
    let tidy = std::fs::read_to_string(m).unwrap();
    assert_eq!(tidy, "agent Ann, Bob\n\nfact lit: bool = false\naction light(x: Agent)\n  effect:  lit = true\n  seen by: everyone\ntimeline:\n  e1: light(Ann)  # first\n");
}

#[test]
fn weave_stitches_stories() {
    let d = scratch("weave");
    let out_f = d.join("woven.ken");
    let out_f = out_f.to_str().unwrap();
    let (ok, out) = ken(&["weave", "tests/weave/key.ken", "tests/weave/letter.ken", "--out", out_f]);
    assert!(ok, "{}", out);
    assert!(out.contains("3 characters, 1 in more than one story: Bob"), "{}", out);
    assert!(out.contains("5 events, 1 shared: feast"), "{}", out);
    assert!(out.contains("checked: 3 expectation(s) hold, 0 failed; 0 error(s)"), "{}", out);
    let woven = std::fs::read_to_string(out_f).unwrap();
    assert!(woven.contains("  k1: take_key(Ann)\n  l1: write(Dee)\n  feast: feast()\n  k2:"), "{}", woven);
    // a clash is reported, and nothing is written
    let bad = d.join("bad.ken");
    let src = std::fs::read_to_string("tests/weave/key.ken").unwrap().replace("fact has_key(Agent): bool = false", "fact has_key(Agent): bool = false\nfact letter_sent: bool = true");
    std::fs::write(&bad, src).unwrap();
    let (ok, out) = ken(&["weave", bad.to_str().unwrap(), "tests/weave/letter.ken"]);
    assert!(!ok && out.contains("fact `letter_sent` is written differently"), "{}", out);
}

#[test]
fn watch_runs_the_command() {
    let (ok, out) = ken(&["watch", "examples/sally_anne.ken", "-q", "--runs", "1"]);
    assert!(ok && out.contains("ken watch: check examples/sally_anne.ken -q") && out.contains("expectation(s) hold"), "{}", out);
}

/// The guide's story must stay a story that checks.
#[test]
fn guide_story_checks() {
    let (ok, guide) = ken(&["guide"]);
    assert!(ok && guide.contains("ken check FILE"), "{}", guide);
    let story: String = guide
        .split("```ken\n")
        .nth(1)
        .and_then(|s| s.split("\n```").next())
        .expect("a ```ken block in the guide")
        .to_string();
    let f = scratch("guide").join("guide.ken");
    std::fs::write(&f, story).unwrap();
    let (ok, out) = ken(&["check", f.to_str().unwrap()]);
    assert!(ok && out.contains(" 0 failed; 0 error(s), 0 warning(s)"), "{}", out);
    let (ok, spec) = ken(&["guide", "--spec"]);
    assert!(ok && spec.contains("## 11. Keywords"), "{}", spec);
}
