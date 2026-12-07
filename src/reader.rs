//! `ken reader`: what the reader knows, chapter by chapter, when the story is told in
//! the order its `telling:` gives, each chapter through its point-of-view character.
//!
//! The reader is one more person in the world. They see a told event as the chapter's
//! point-of-view character saw it (or plainly, when the chapter has none), and nothing
//! of events not yet told. After each chapter the whole story is replayed with what has
//! been told so far, and the reader's beliefs are read at the latest moment told. So a
//! flashback in chapter 9 changes what the reader makes of chapter 2, as it should.
//!
//! From that come the writer's levers: what the reader is fooled about (a twist to
//! come), where the reader knows more than a character (dramatic irony), where a
//! character knows more than the reader (a mystery), and what is never revealed.

use crate::check::{Checker, Engine};
use crate::engine::{ReaderCfg, READER};
use crate::json::{obj, s, strs, J};
use crate::limits::{believes_at, denies_at, fact_text};
use crate::value::Value;
use std::collections::HashMap;
use std::rc::Rc;

pub const READER_NAME: &str = "Reader";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum St {
    /// believes it, and it's true
    Knows,
    /// neither believes it nor its opposite
    Open,
    /// believes the opposite, but only because nothing has been told: what anyone
    /// would assume (a reveal is coming)
    Unaware,
    /// believes the opposite because of what was told (a twist is coming)
    Fooled,
}

impl St {
    fn word(self) -> &'static str {
        match self {
            St::Knows => "knows",
            St::Open => "open",
            St::Unaware => "unaware",
            St::Fooled => "fooled",
        }
    }
}

/// What one chapter leaves the reader, and each character, believing.
pub struct ChapterOut {
    pub label: String,
    pub pov: Option<String>,
    /// the latest moment told so far, where beliefs are read
    pub at: String,
    /// per row (see `Report::rows`): None if the row's fact doesn't hold then
    pub reader: Vec<Option<St>>,
    /// per row, per character
    pub chars: Vec<Vec<Option<St>>>,
}

pub struct Report {
    pub file: String,
    /// rows: a fact with the value it has at some chapter's moment
    pub rows: Vec<String>,
    pub agents: Vec<String>,
    pub chapters: Vec<ChapterOut>,
}

type Load = fn(&str, &str, &HashMap<String, i64>) -> Result<crate::world::Program, String>;

/// One chapter's replay, as plain data so it can cross threads.
struct Raw {
    at: String,
    /// (slot name, true value shown, reader, per character, the reader's firm belief,
    /// the fact's name)
    facts: Vec<(String, String, St, Vec<St>, Option<String>, String)>,
    /// the facts something told so far speaks of: said, needed, or changed
    touched: std::collections::HashSet<String>,
}

fn status(m: &crate::kripke::Model, a: u32, slot: usize, v: &Value) -> St {
    let w = m.actual;
    if believes_at(m, a, w, slot, v) {
        St::Knows
    } else if denies_at(m, a, w, slot, v) {
        St::Fooled
    } else {
        St::Open
    }
}

/// The story replayed with chapters ..=k told (`None`: nothing told, the reader's
/// assumptions), read at the latest moment told by chapter `at_of`.
fn run_chapter(
    load: Load,
    file: &str,
    src: &str,
    given: &HashMap<String, i64>,
    k: Option<usize>,
    reads: &[usize],
) -> Result<Vec<Raw>, String> {
    let prog = load(file, src, given)?;
    let w = &prog.worlds[0];
    let reader = w.agent_names[READER_NAME];
    let mut told: HashMap<usize, Option<u32>> = HashMap::new();
    let mut touched = std::collections::HashSet::new();
    for ch in w.telling.iter().take(k.map_or(0, |k| k + 1)) {
        for &t in &ch.steps {
            let mut reads = vec![];
            for c in &w.steps[t].actions {
                let info = w.actions.get(&c.name);
                // seen through someone's eyes, an action that can pass for another (`as`)
                // may not have shown what it really was
                let disguised = |items: &Option<Vec<crate::ast::SeenItem>>| {
                    items.iter().flatten().any(|it| {
                        it.mods.iter().any(|m| matches!(m, crate::ast::Modifier::As(_)))
                    })
                };
                if ch.pov.is_some()
                    && (info.is_some_and(|i| disguised(&i.seen_by))
                        || disguised(&w.steps[t].seen_by))
                {
                    continue;
                }
                c.args
                    .iter()
                    .for_each(|a| crate::world::collect_reads(a, &mut reads));
                if let Some(info) = info {
                    info.needs
                        .iter()
                        .for_each(|e| crate::world::collect_reads(e, &mut reads));
                    info.effects
                        .iter()
                        .for_each(|e| crate::world::collect_reads(&e.target, &mut reads));
                }
            }
            touched.extend(reads.into_iter().map(|(n, _)| n));
        }
    }
    for ch in w.telling.iter().take(k.map_or(0, |k| k + 1)) {
        for &t in &ch.steps {
            match (told.get(&t), ch.pov) {
                (Some(None), _) => {} // shown plainly once: nothing more to see
                _ => {
                    told.insert(t, ch.pov);
                }
            }
        }
    }
    READER.with(|r| {
        *r.borrow_mut() = Some(Rc::new(ReaderCfg {
            world: 0,
            agent: reader,
            told,
        }))
    });
    let checker = Checker::new(&prog, Engine::Explicit);
    checker.check();
    READER.with(|r| *r.borrow_mut() = None);
    let run = checker.run_of(0).ok_or("the story could not be run")?;
    let mut out = vec![];
    for &at_of in reads {
        let at = *w.telling[..=at_of]
            .iter()
            .flat_map(|c| c.steps.iter())
            .max()
            .unwrap_or(&0);
        let snap = run.snaps.get(at).ok_or(format!(
            "the story stops before '{}' (it has an error there; run `ken check`)",
            w.steps[at].label
        ))?;
        let m = &snap.model;
        let truth = &m.vals[m.actual as usize];
        let chars: Vec<u32> = (0..w.agents.len() as u32)
            .filter(|&b| b != reader && w.agents[b as usize].sees_all_of.is_none())
            .collect();
        let dishonest = w
            .relevant
            .iter()
            .any(|&sl| w.slots[sl].fact == "honest" && truth[sl] != Value::Bool(true));
        let mut facts = vec![];
        let mut slots: Vec<usize> = w
            .relevant
            .iter()
            .copied()
            .filter(|&sl| {
                !w.slots[sl]
                    .args
                    .iter()
                    .any(|x| matches!(x, Value::Agent(0, a) if *a == reader))
                    && (w.slots[sl].fact != "honest" || dishonest)
            })
            .collect();
        slots.sort_unstable();
        for sl in slots {
            let v = &truth[sl];
            let rs = if m.succ(reader, m.actual).is_empty() {
                St::Open
            } else {
                status(m, reader, sl, v)
            };
            let cs = chars.iter().map(|&b| status(m, b, sl, v)).collect();
            let name = crate::mind::slot_name(&prog, 0, sl);
            let succ = m.succ(reader, m.actual);
            let firm = succ.first().and_then(|&f| {
                let x = &m.vals[f as usize][sl];
                succ.iter()
                    .all(|&y| &m.vals[y as usize][sl] == x)
                    .then(|| prog.show(x))
            });
            facts.push((
                name.clone(),
                fact_text(&prog, &name, v),
                rs,
                cs,
                firm,
                w.slots[sl].fact.clone(),
            ));
        }
        out.push(Raw {
            at: w.steps[at].label.clone(),
            facts,
            touched: touched.clone(),
        });
    }
    Ok(out)
}

pub fn reader(
    load: Load,
    file: &str,
    src: &str,
    given: &HashMap<String, i64>,
) -> Result<Report, String> {
    let prog = load(file, src, given)?;
    if prog.worlds.len() > 1 {
        return Err("`ken reader` works on one-world stories for now".into());
    }
    let w = &prog.worlds[0];
    if w.agent_names.contains_key(READER_NAME) {
        return Err(format!(
            "the story has an agent called {}; `ken reader` needs that name for the reader",
            READER_NAME
        ));
    }
    if w.telling.is_empty() {
        return Err("the story has no `telling:`. Add one: chapters, each through someone's eyes, e.g.\n\n  telling:\n    ch1 (Ann): start, e1\n    ch2 (Bob): e2, e3\n    ch3: e4          # no one named: shown plainly\n".into());
    }
    let agents: Vec<String> = w
        .agents
        .iter()
        .filter(|a| a.sees_all_of.is_none())
        .map(|a| a.name.clone())
        .collect();
    let chapters: Vec<(String, Option<String>)> = w
        .telling
        .iter()
        .map(|c| {
            (
                c.label.clone(),
                c.pov.map(|p| w.agents[p as usize].name.clone()),
            )
        })
        .collect();
    // the reader is one more agent, declared at the end so line numbers stay put
    let src2 = format!("{}\nagent {}\n", src, READER_NAME);
    let n = chapters.len();
    let threads = std::thread::available_parallelism()
        .map(|x| x.get())
        .unwrap_or(1)
        .min(n)
        .max(1);
    // jobs 0..n: the chapters; n: one run with nothing told, read at each chapter's
    // moment, to tell being fooled from merely not knowing yet
    let jobs = n + 1;
    let all: Vec<usize> = (0..n).collect();
    let mut raws: Vec<Option<Result<Vec<Raw>, String>>> = (0..jobs).map(|_| None).collect();
    std::thread::scope(|sc| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                let (src2, all) = (&src2, &all);
                sc.spawn(move || {
                    (t..jobs)
                        .step_by(threads)
                        .map(|j| {
                            let r = if j < n {
                                run_chapter(load, file, src2, given, Some(j), &[j])
                            } else {
                                run_chapter(load, file, src2, given, None, all)
                            };
                            (j, r)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for h in handles {
            for (k, r) in h.join().unwrap_or_default() {
                raws[k] = Some(r);
            }
        }
    });
    // rows: each fact with each value it has at some chapter's moment
    let mut rows: Vec<String> = vec![];
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut order: Vec<(String, usize)> = vec![]; // (slot name, row) for sorting
    let mut raws: Vec<Vec<Raw>> = raws
        .into_iter()
        .map(|r| r.unwrap_or(Err("a chapter's replay failed".into())))
        .collect::<Result<_, _>>()?;
    let assumed: Vec<Raw> = raws.pop().unwrap_or_default();
    let mut raws: Vec<Raw> = raws.into_iter().flatten().collect();
    for (r, a) in raws.iter_mut().zip(&assumed) {
        for f in r.facts.iter_mut() {
            // led there by something told about it, or only assuming what anyone would
            if f.2 == St::Fooled && !r.touched.contains(&f.5) {
                let base = a
                    .facts
                    .iter()
                    .find(|x| x.1 == f.1)
                    .and_then(|x| x.4.clone());
                if f.4.is_some() && f.4 == base {
                    f.2 = St::Unaware;
                }
            }
        }
    }
    for r in &raws {
        for (name, text, _, _, _, _) in &r.facts {
            if !index.contains_key(text) {
                index.insert(text.clone(), rows.len());
                order.push((name.clone(), rows.len()));
                rows.push(text.clone());
            }
        }
    }
    let nc = agents.len();
    let mut outs = vec![];
    for (k, r) in raws.into_iter().enumerate() {
        let mut reader = vec![None; rows.len()];
        let mut chars = vec![vec![None; nc]; rows.len()];
        for (_, text, rs, cs, _, _) in r.facts {
            let i = index[&text];
            reader[i] = Some(rs);
            for (j, c) in cs.into_iter().enumerate() {
                chars[i][j] = Some(c);
            }
        }
        outs.push(ChapterOut {
            label: chapters[k].0.clone(),
            pov: chapters[k].1.clone(),
            at: r.at,
            reader,
            chars,
        });
    }
    // sort rows by fact name, keeping the order values appeared in
    order.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let perm: Vec<usize> = order.iter().map(|x| x.1).collect();
    let rows2 = perm.iter().map(|&i| rows[i].clone()).collect();
    for c in outs.iter_mut() {
        c.reader = perm.iter().map(|&i| c.reader[i]).collect();
        c.chars = perm.iter().map(|&i| c.chars[i].clone()).collect();
    }
    Ok(Report {
        file: file.to_string(),
        rows: rows2,
        agents,
        chapters: outs,
    })
}

// ------------------------------------------------------------------ output

fn span(r: &Report, a: usize, b: usize) -> String {
    let (x, y) = (&r.chapters[a].label, &r.chapters[b].label);
    if a == b {
        format!("at {}", x)
    } else if a == 0 && b + 1 == r.chapters.len() {
        "throughout".into()
    } else if a == 0 {
        format!("{}..{}", x, y)
    } else if b + 1 == r.chapters.len() {
        format!("from {}", x)
    } else {
        format!("{}..{}", x, y)
    }
}

/// Runs of one status in a row: (status, first chapter, last chapter).
fn runs(st: &[Option<St>]) -> Vec<(St, usize, usize)> {
    let mut out: Vec<(St, usize, usize)> = vec![];
    for (i, x) in st.iter().enumerate() {
        let Some(x) = x else { continue };
        match out.last_mut() {
            Some((s, _, b)) if s == x && *b + 1 == i => *b = i,
            _ => out.push((*x, i, i)),
        }
    }
    out
}

fn names(xs: &[String], max: usize) -> String {
    if xs.len() <= max {
        xs.join(", ")
    } else {
        format!("{} (+{})", xs[..max].join(", "), xs.len() - max)
    }
}

/// Characters with status `st` on row i, over chapters a..=b (any chapter).
fn who(r: &Report, i: usize, a: usize, b: usize, pred: impl Fn(St) -> bool) -> Vec<String> {
    let mut out = vec![];
    for (j, name) in r.agents.iter().enumerate() {
        if (a..=b).any(|k| r.chapters[k].chars[i][j].is_some_and(&pred)) {
            out.push(name.clone());
        }
    }
    out
}

const LEGEND: &str = "knows: what's been told settles it · open: the reader can't tell yet · unaware: assumes the ordinary, wrongly · fooled: was led to believe the opposite";

pub fn text(r: &Report, all: bool) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{} as told, {} chapter(s):\n",
        r.file,
        r.chapters.len()
    ));
    for c in &r.chapters {
        let pov = c
            .pov
            .as_deref()
            .map(|p| format!(" ({})", p))
            .unwrap_or_default();
        out.push_str(&format!("  {}{}, up to {}\n", c.label, pov, c.at));
    }
    out.push_str(&format!("\n{}\n", LEGEND));
    let n = r.chapters.len();
    let reader_row =
        |i: usize| -> Vec<Option<St>> { r.chapters.iter().map(|c| c.reader[i]).collect() };
    let background = |i: usize| {
        reader_row(i)
            .iter()
            .all(|x| x.is_none() || *x == Some(St::Knows))
    };
    let shown: Vec<usize> = (0..r.rows.len())
        .filter(|&i| all || !background(i))
        .collect();
    let width = shown
        .iter()
        .map(|&i| r.rows[i].chars().count())
        .max()
        .unwrap_or(0)
        .min(44);
    out.push_str("\nWhat the reader believes, at the latest moment told:\n");
    for &i in &shown {
        let chain: Vec<String> = runs(&reader_row(i))
            .into_iter()
            .map(|(st, a, b)| format!("{} {}", st.word(), span(r, a, b)))
            .collect();
        out.push_str(&format!(
            "  {:<width$}  {}\n",
            r.rows[i],
            chain.join(" · "),
            width = width
        ));
    }
    let hidden = r.rows.len() - shown.len();
    if hidden > 0 {
        out.push_str(&format!(
            "  (never in doubt: {} fact(s); --all lists them)\n",
            hidden
        ));
    }
    // reveals and twists
    let mut reveals = vec![];
    for i in 0..r.rows.len() {
        let rr = reader_row(i);
        for k in 1..n {
            if rr[k] == Some(St::Knows) {
                match rr[k - 1] {
                    Some(St::Fooled) => reveals.push((
                        k,
                        format!(
                            "{}  (a twist: the reader was led to believe otherwise)",
                            r.rows[i]
                        ),
                    )),
                    Some(St::Open) | Some(St::Unaware) => reveals.push((k, r.rows[i].clone())),
                    _ => {}
                }
            }
        }
    }
    if !reveals.is_empty() {
        reveals.sort_by_key(|x| x.0);
        out.push_str("\nReveals:\n");
        let lw = r
            .chapters
            .iter()
            .map(|c| c.label.chars().count())
            .max()
            .unwrap_or(0);
        for (k, t) in reveals {
            out.push_str(&format!("  {:<lw$}  {}\n", r.chapters[k].label, t, lw = lw));
        }
    }
    // dramatic irony and mysteries, as runs over the chapters
    let mut irony = vec![];
    let mut mystery = vec![];
    for i in 0..r.rows.len() {
        let rr = reader_row(i);
        let fooled_char = |k: usize| {
            r.chapters[k].chars[i]
                .iter()
                .any(|x| *x == Some(St::Fooled))
        };
        let knowing_char = |k: usize| r.chapters[k].chars[i].iter().any(|x| *x == Some(St::Knows));
        let ir: Vec<Option<St>> = (0..n)
            .map(|k| (rr[k] == Some(St::Knows) && fooled_char(k)).then_some(St::Knows))
            .collect();
        for (_, a, b) in runs(&ir) {
            irony.push((a, i, b, who(r, i, a, b, |x| x == St::Fooled)));
        }
        let my: Vec<Option<St>> = (0..n)
            .map(|k| (rr[k].is_some_and(|x| x != St::Knows) && knowing_char(k)).then_some(St::Open))
            .collect();
        for (_, a, b) in runs(&my) {
            mystery.push((a, i, b, who(r, i, a, b, |x| x == St::Knows)));
        }
    }
    for (title, list, what) in [
        (
            "Dramatic irony (the reader knows; these characters are fooled):",
            &mut irony,
            "",
        ),
        (
            "Mysteries (these characters know; the reader doesn't):",
            &mut mystery,
            "",
        ),
    ] {
        if list.is_empty() {
            continue;
        }
        let _ = what;
        list.sort_by_key(|x| (x.0, x.1));
        out.push_str(&format!("\n{}\n", title));
        for (a, i, b, ws) in list.iter() {
            out.push_str(&format!(
                "  {:<width$}  {:<14} {}\n",
                r.rows[*i],
                span(r, *a, *b),
                names(ws, 5),
                width = width
            ));
        }
    }
    // never revealed
    let unrevealed: Vec<String> = (0..r.rows.len())
        .filter(|&i| reader_row(i)[n - 1].is_some_and(|x| x != St::Knows))
        .map(|i| format!("{} ({})", r.rows[i], reader_row(i)[n - 1].unwrap().word()))
        .collect();
    if !unrevealed.is_empty() {
        out.push_str("\nNot known to the reader at the end:\n");
        for u in unrevealed {
            out.push_str(&format!("  {}\n", u));
        }
    }
    out
}

/// One chapter: what the reader knows, can't tell, and is fooled about, and where they
/// stand against each character.
pub fn text_at(r: &Report, k: usize) -> String {
    let c = &r.chapters[k];
    let pov = c
        .pov
        .as_deref()
        .map(|p| format!(" ({})", p))
        .unwrap_or_default();
    let mut out = format!("After {}{}, up to {}:\n", c.label, pov, c.at);
    for (head, st) in [
        ("the reader knows", St::Knows),
        ("the reader can't tell", St::Open),
        ("the reader assumes wrongly (nothing told yet)", St::Unaware),
        ("the reader is fooled about", St::Fooled),
    ] {
        let rows: Vec<usize> = (0..r.rows.len())
            .filter(|&i| c.reader[i] == Some(st))
            .collect();
        if rows.is_empty() {
            continue;
        }
        out.push_str(&format!("  {}:\n", head));
        for i in rows {
            let note = match st {
                St::Knows => {
                    let f = who(r, i, k, k, |x| x == St::Fooled);
                    if f.is_empty() {
                        String::new()
                    } else {
                        format!("fooled: {}", names(&f, 5))
                    }
                }
                _ => {
                    let f = who(r, i, k, k, |x| x == St::Knows);
                    if f.is_empty() {
                        String::new()
                    } else {
                        format!("known to: {}", names(&f, 5))
                    }
                }
            };
            out.push_str(
                &format!("    {:<44}  {}\n", r.rows[i], note)
                    .trim_end()
                    .to_string(),
            );
            out.push('\n');
        }
    }
    out
}

pub fn json(r: &Report) -> J {
    obj(vec![
        ("file", s(r.file.clone())),
        ("facts", strs(r.rows.clone())),
        ("characters", strs(r.agents.clone())),
        (
            "chapters",
            J::Arr(
                r.chapters
                    .iter()
                    .map(|c| {
                        let st = |x: &Option<St>| x.map(|x| s(x.word())).unwrap_or(J::Null);
                        obj(vec![
                            ("label", s(c.label.clone())),
                            ("pov", c.pov.clone().map(J::Str).unwrap_or(J::Null)),
                            ("at", s(c.at.clone())),
                            ("reader", J::Arr(c.reader.iter().map(st).collect())),
                            (
                                "characters",
                                J::Arr(
                                    c.chars
                                        .iter()
                                        .map(|row| J::Arr(row.iter().map(st).collect()))
                                        .collect(),
                                ),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}
