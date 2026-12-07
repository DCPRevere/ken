//! `ken limits`: what the story forces a character to know, and what it forbids them
//! from knowing, at every step. "At t3 Holden must know the Canterbury is gone, could
//! work out who has the cube, and cannot know that Fred knows who built the ships."
//!
//! For a writer this is the fence around a point-of-view scene: a scene may lean on
//! anything under "must know"; anything under "could work it out" needs a
//! `concludes`; anything under "cannot know" needs a new event first, because nothing
//! the character saw or was told allows it.

use crate::check::{Checker, Engine};
use crate::json::{obj, s, strs, J};
use crate::kripke::Model;
use crate::state::Level;
use crate::value::Value;
use crate::world::Program;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum St {
    /// believes it, and it is true: the story fixes it
    Knows,
    /// doesn't believe it, but what they saw and trusted settles it
    Could,
    /// nothing they saw or trusted settles it
    Cannot,
    /// as Cannot, and they believe the opposite
    Misled,
}

impl St {
    fn word(self) -> &'static str {
        match self {
            St::Knows => "knows",
            St::Could => "could",
            St::Cannot => "cannot",
            St::Misled => "misled",
        }
    }
}

pub struct Row {
    /// None: a fact. Some(b): what agent b believes about a fact.
    pub about: Option<String>,
    pub text: String,
    pub st: Vec<Option<St>>,
}

impl Row {
    /// Known at every step it exists, from the start: shared ground, not a limit.
    /// For another's mind, known whenever it holds at all is no limit either.
    fn background(&self) -> bool {
        (self.st[0] == Some(St::Knows) || self.about.is_some())
            && self.st.iter().all(|x| x.is_none() || *x == Some(St::Knows))
    }
}

pub struct Limits {
    pub agent: String,
    pub rows: Vec<Row>,
}

pub struct Report {
    pub file: String,
    pub world: String,
    pub labels: Vec<String>,
    pub happened: Vec<String>,
    pub errors: usize,
    pub agents: Vec<Limits>,
}

/// The single value every successor gives a slot, if they agree.
fn firm(m: &Model, a: u32, w: u32, slot: usize) -> Option<&Value> {
    let succ = m.succ(a, w);
    let first = &m.vals[*succ.first()? as usize][slot];
    succ.iter()
        .all(|v| &m.vals[*v as usize][slot] == first)
        .then_some(first)
}

/// Contradictory beliefs (no possible world) believe nothing here, not everything.
pub(crate) fn believes_at(m: &Model, a: u32, w: u32, slot: usize, val: &Value) -> bool {
    let s = m.succ(a, w);
    !s.is_empty() && s.iter().all(|v| &m.vals[*v as usize][slot] == val)
}

pub(crate) fn denies_at(m: &Model, a: u32, w: u32, slot: usize, val: &Value) -> bool {
    let s = m.succ(a, w);
    !s.is_empty() && s.iter().all(|v| &m.vals[*v as usize][slot] != val)
}

/// `p`, `not p` or `x = v`.
pub(crate) fn fact_text(prog: &Program, name: &str, v: &Value) -> String {
    match v {
        Value::Bool(true) => name.to_string(),
        Value::Bool(false) => format!("not {}", name),
        _ => format!("{} = {}", name, prog.show(v)),
    }
}

pub fn limits(
    prog: &Program,
    file: &str,
    agent: Option<&str>,
    world: Option<&str>,
    about: Option<&str>,
) -> Result<Report, String> {
    let wid = match (agent, world) {
        (Some(a), _) => crate::mind::find_agent(prog, a, world)?.0,
        (None, Some(w)) => prog.world_by_name(w).ok_or(format!("no world '{}'", w))?,
        (None, None) => 0,
    };
    let w = &prog.worlds[wid];
    let checker = Checker::new(prog, Engine::Explicit);
    let report = checker.check();
    let run = checker
        .run_of(wid)
        .ok_or(format!("world '{}' could not be run", w.name))?;
    let n = run.snaps.len();
    let mut slots: Vec<usize> = w.relevant.iter().copied().collect();
    slots.retain(|&slot| {
        w.slots[slot].fact != "honest"
            || run
                .snaps
                .iter()
                .any(|sn| sn.model.vals[sn.model.actual as usize][slot] != Value::Bool(true))
    });
    let names: HashMap<usize, String> = slots
        .iter()
        .map(|&sl| (sl, crate::mind::slot_name(prog, wid, sl)))
        .collect();
    slots.sort_by_key(|sl| names[sl].clone());
    let others: Vec<u32> = (0..w.agents.len() as u32)
        .filter(|&b| w.agents[b as usize].sees_all_of.is_none())
        .collect();
    let about_id = match about {
        Some(b) => Some(
            *w.agent_names
                .get(b)
                .ok_or(format!("no agent '{}' in world '{}'", b, w.name))?,
        ),
        None => None,
    };
    let who: Vec<u32> = match agent {
        Some(a) => vec![w.agent_names[a]],
        None => others.clone(),
    };
    let mut out = vec![];
    for &a in &who {
        let ded = checker.deducible_models(wid, a)?;
        let mut rows: Vec<Row> = vec![];
        // keyed by whose mind, the fact, the value, and whether that belief is wrong then
        let mut index: HashMap<(Option<u32>, usize, Value, bool), usize> = HashMap::new();
        let mut put = |rows: &mut Vec<Row>, key: (Option<u32>, usize, Value, bool), text: String, t: usize, st: St| {
            let i = *index.entry(key.clone()).or_insert_with(|| {
                rows.push(Row {
                    about: key.0.map(|b| w.agents[b as usize].name.clone()),
                    text,
                    st: vec![None; n],
                });
                rows.len() - 1
            });
            rows[i].st[t] = Some(st);
        };
        for (t, sn) in run.snaps.iter().enumerate() {
            let m: &Model = &sn.model;
            let act = m.actual;
            if m.succ(a, act).is_empty() {
                continue; // contradictory beliefs: no limits to speak of
            }
            let dm: &Rc<Model> = &ded[t];
            let dsucc = dm.succ(a, dm.actual);
            let truth = &m.vals[act as usize];
            // facts
            if about_id.is_none() {
                for &sl in &slots {
                    let v = &truth[sl];
                    let st = if believes_at(m, a, act, sl, v) {
                        St::Knows
                    } else if !dsucc.is_empty() && believes_at(dm, a, dm.actual, sl, v) {
                        St::Could
                    } else if denies_at(m, a, act, sl, v) {
                        St::Misled
                    } else {
                        St::Cannot
                    };
                    put(&mut rows, (None, sl, v.clone(), false), fact_text(prog, &names[&sl], v), t, st);
                }
            }
            // other minds: what b believes, where a has a view of the fact or b is wrong
            for &b in &others {
                if b == a || about_id.is_some_and(|x| x != b) {
                    continue;
                }
                let base = |x: u32| w.agents[x as usize].person.unwrap_or(x);
                if base(b) == base(a) {
                    continue; // another segment of the same person
                }
                for &sl in &slots {
                    let Some(v) = firm(m, b, act, sl) else { continue };
                    let wrong = *v != truth[sl];
                    if !wrong && firm(m, a, act, sl).is_none() {
                        continue;
                    }
                    let bel = |mm: &Model, x: u32| believes_at(mm, b, x, sl, v);
                    let mine = m.succ(a, act);
                    let st = if mine.iter().all(|&x| bel(m, x)) {
                        St::Knows
                    } else if !dsucc.is_empty() && dsucc.iter().all(|&x| bel(dm, x)) {
                        St::Could
                    } else if mine.iter().all(|&x| !bel(m, x)) {
                        St::Misled
                    } else {
                        St::Cannot
                    };
                    let bn = &w.agents[b as usize].name;
                    let text = if wrong {
                        format!("{} believes {} (wrongly)", bn, fact_text(prog, &names[&sl], v))
                    } else {
                        format!("{} knows {}", bn, fact_text(prog, &names[&sl], v))
                    };
                    put(&mut rows, (Some(b), sl, v.clone(), wrong), text, t, st);
                }
            }
        }
        // facts first, then other minds grouped by whose mind
        rows.sort_by_key(|x| x.about.clone());
        out.push(Limits {
            agent: w.agents[a as usize].name.clone(),
            rows,
        });
    }
    Ok(Report {
        file: file.to_string(),
        world: w.name.clone(),
        labels: w.steps.iter().map(|s| s.label.clone()).collect(),
        happened: run.snaps.iter().map(|sn| prog.show_actions(&sn.actual)).collect(),
        errors: report.diags.iter().filter(|d| d.level == Level::Error).count(),
        agents: out,
    })
}

// ------------------------------------------------------------------ output

/// Runs of one status: (status, first step, last step).
fn runs(st: &[Option<St>]) -> Vec<(St, usize, usize)> {
    let mut out: Vec<(St, usize, usize)> = vec![];
    for (t, x) in st.iter().enumerate() {
        let Some(x) = x else { continue };
        match out.last_mut() {
            Some((y, _, end)) if y == x && *end + 1 == t => *end = t,
            _ => out.push((*x, t, t)),
        }
    }
    out
}

fn span(r: &Report, a: usize, b: usize) -> String {
    let last = r.labels.len() - 1;
    match (a, b) {
        (0, b) if b == last => "throughout".into(),
        (a, b) if a == b => format!("at {}", r.labels[a]),
        (a, b) if b == last => format!("from {}", r.labels[a]),
        (a, b) => format!("{}..{}", r.labels[a], r.labels[b]),
    }
}

const LEGEND: &str = "knows: the story fixes it · could: could work it out (needs a `concludes`) · \
cannot: nothing they saw or heard allows it · misled: cannot, and believes the opposite";

fn header(r: &Report, out: &mut String) {
    if r.errors > 0 {
        out.push_str(&format!(
            "warning: the story has {} error(s); run `ken check` first, as this may be wrong\n",
            r.errors
        ));
    }
}

/// Every limit over the whole story, one line per fact, as runs of status.
pub fn text(r: &Report, all: bool) -> String {
    let mut out = String::new();
    header(r, &mut out);
    out.push_str(&format!("{}\n", LEGEND));
    for l in &r.agents {
        out.push_str(&format!("\n{} ({}, world {})\n", l.agent, r.file, r.world));
        let width = l
            .rows
            .iter()
            .filter(|x| all || !x.background())
            .map(|x| x.text.chars().count())
            .max()
            .unwrap_or(0)
            .min(48);
        let mut hidden = (0, 0);
        for (head, level2) in [("facts", false), ("other minds", true)] {
            let rows: Vec<&Row> = l
                .rows
                .iter()
                .filter(|x| x.about.is_some() == level2)
                .filter(|x| {
                    let bg = x.background();
                    if bg && !all {
                        if level2 { hidden.1 += 1 } else { hidden.0 += 1 }
                    }
                    all || !bg
                })
                .collect();
            if rows.is_empty() {
                continue;
            }
            out.push_str(&format!("  {}:\n", head));
            for x in rows {
                let chain: Vec<String> = runs(&x.st)
                    .into_iter()
                    .map(|(st, a, b)| format!("{} {}", st.word(), span(r, a, b)))
                    .collect();
                out.push_str(&format!("    {:<width$}  {}\n", x.text, chain.join(" · "), width = width));
            }
        }
        if hidden != (0, 0) {
            out.push_str(&format!(
                "  (never in doubt: {} fact(s) known from the start, {} belief(s) of others known whenever held; --all lists them)\n",
                hidden.0, hidden.1
            ));
        }
    }
    out
}

/// The limits at one step, grouped: must know, believes otherwise, could, cannot.
pub fn text_at(r: &Report, t: usize, all: bool) -> String {
    let mut out = String::new();
    header(r, &mut out);
    for l in &r.agents {
        out.push_str(&format!(
            "{} at {}: {}\n",
            l.agent,
            r.labels[t],
            if t == 0 { "start".to_string() } else { r.happened[t].clone() }
        ));
        let groups = [
            (St::Knows, "must know"),
            (St::Could, "could work out, but only with a `concludes`"),
            (St::Misled, "cannot know, and believes the opposite"),
            (St::Cannot, "cannot know: it needs a new event first"),
        ];
        let width = l.rows.iter().map(|x| x.text.chars().count()).max().unwrap_or(0).min(48);
        let mut hidden = 0;
        for (want, head) in groups {
            let mut lines = vec![];
            for x in &l.rows {
                if x.st[t] != Some(want) {
                    continue;
                }
                if want == St::Knows && x.background() && !all {
                    hidden += 1;
                    continue;
                }
                let rs = runs(&x.st);
                let i = rs.iter().position(|(_, a, b)| *a <= t && t <= *b).unwrap();
                let (_, a, b) = rs[i];
                let note = if want == St::Knows {
                    if a == 0 { "from the start".to_string() } else { format!("since {}", r.labels[a]) }
                } else {
                    match rs.get(i + 1) {
                        Some((nx, na, _)) if *na == b + 1 => {
                            format!("until {} (then {})", r.labels[*na], nx.word())
                        }
                        _ if b + 1 < r.labels.len() => format!("until {}", r.labels[b + 1]),
                        _ => "to the end".into(),
                    }
                };
                lines.push(format!("    {:<width$}  {}\n", x.text, note, width = width));
            }
            if !lines.is_empty() {
                out.push_str(&format!("  {}:\n", head));
                for ln in lines {
                    out.push_str(&ln);
                }
            }
        }
        if hidden > 0 {
            out.push_str(&format!("  (and {} thing(s) known from the start; --all lists them)\n", hidden));
        }
        out.push('\n');
    }
    out
}

pub fn json(r: &Report, at: Option<usize>, all: bool) -> J {
    let agents = r
        .agents
        .iter()
        .map(|l| {
            let rows = l
                .rows
                .iter()
                .filter(|x| all || !x.background())
                .filter(|x| at.is_none_or(|t| x.st[t].is_some()))
                .map(|x| {
                    let mut f = vec![
                        ("fact", s(x.text.clone())),
                        ("about", x.about.clone().map(J::Str).unwrap_or(J::Null)),
                    ];
                    match at {
                        Some(t) => f.push(("status", s(x.st[t].unwrap().word()))),
                        None => f.push((
                            "status",
                            J::Arr(x.st.iter().map(|y| y.map(|z| s(z.word())).unwrap_or(J::Null)).collect()),
                        )),
                    }
                    obj(f)
                })
                .collect();
            obj(vec![("agent", s(l.agent.clone())), ("limits", J::Arr(rows))])
        })
        .collect();
    obj(vec![
        ("file", s(r.file.clone())),
        ("world", s(r.world.clone())),
        ("errors", J::Num(r.errors as i64)),
        (
            "steps",
            match at {
                Some(t) => strs(vec![r.labels[t].clone()]),
                None => strs(r.labels.clone()),
            },
        ),
        ("agents", J::Arr(agents)),
    ])
}
