//! `ken how`: which one new event would make something true. "How could Jon come to
//! know who his mother was?" → the events that, added at the end (or before a given
//! event), make `Jon knows jon_targaryen` hold without breaking anything else.
//!
//! Candidates are: someone telling or announcing the parts of the formula, and every
//! action whose needs or effects touch a fact the formula reads. Each is tried in a
//! copy of the story, in parallel.

use crate::ast::E;
use crate::check::{Checker, Engine};
use crate::state::Level;
use crate::tools::{collect_agents, event_block, tellable};
use crate::world::{collect_reads, Program};
use std::collections::{HashMap, HashSet};

type Load = fn(&str, &str, &HashMap<String, i64>) -> Result<Program, String>;

/// Where to add the event, and where the formula must then hold.
struct Place {
    /// the line index to insert at, and the event's indentation
    line: usize,
    ind: usize,
    /// `end`, or the event the formula must hold at
    at: String,
}

fn place(src: &str, prog: &Program, by: Option<&str>) -> Result<Place, String> {
    let lines: Vec<String> = src.lines().map(|s| s.to_string()).collect();
    let w = &prog.worlds[0];
    match by {
        Some(l) => {
            if l == "start" {
                return Err("nothing can be added before `start`".into());
            }
            let (i, _, ind) =
                event_block(&lines, l).ok_or(format!("no event '{}' in the timeline", l))?;
            Ok(Place {
                line: i,
                ind,
                at: l.to_string(),
            })
        }
        None => {
            let last = &w.steps.last().ok_or("the story has no timeline")?.label;
            if last == "start" {
                return Err("the timeline has only `start`; add an event first".into());
            }
            let (_, j, ind) =
                event_block(&lines, last).ok_or("can't find the timeline's last event")?;
            Ok(Place {
                line: j,
                ind,
                at: "end".into(),
            })
        }
    }
}

/// The story with the event added (if any), and the formula expected just after it:
/// at the end, or (with `--by`) at the new event, so still before the given one.
fn with_event(src: &str, p: &Place, ev: Option<&str>, formula: &str) -> String {
    let mut lines: Vec<String> = src.lines().map(|s| s.to_string()).collect();
    let at = match ev {
        Some(ev) => {
            lines.insert(p.line, format!("{}how_added: {}", " ".repeat(p.ind), ev));
            if p.at == "end" {
                "end".to_string()
            } else {
                "how_added".to_string()
            }
        }
        None if p.at == "end" => "end".to_string(),
        None => format!("before {}", p.at),
    };
    lines.push(String::new());
    lines.push(format!("expect at {}:", at));
    lines.push(format!("  {}", formula));
    lines.join("\n") + "\n"
}

/// Whether the formula holds, and the other errors (as "message [@ step]").
fn trial(
    load: Load,
    file: &str,
    src: &str,
    given: &HashMap<String, i64>,
    formula: &str,
) -> Option<(bool, Vec<String>)> {
    let prog = load(file, src, given).ok()?;
    let r = Checker::new(&prog, Engine::Auto).check();
    let own = |m: &str| m.starts_with("expected `") && m.contains(formula);
    let failed = r
        .diags
        .iter()
        .any(|d| d.level == Level::Error && own(&d.msg));
    let errs = r
        .diags
        .iter()
        .filter(|d| d.level == Level::Error && !own(&d.msg))
        .map(|d| match &d.at {
            Some(a) => format!("{} [@ {}]", d.msg, a),
            None => d.msg.clone(),
        })
        .collect();
    Some((!failed, errs))
}

/// Candidate events; sayings carry (teller, content) so they can be weeded first.
fn candidates(prog: &Program, f: &E) -> Vec<(String, Option<(String, String)>)> {
    let w = &prog.worlds[0];
    let mut tells = vec![];
    let mut parts = vec![];
    tellable(f, &mut parts);
    for p in parts {
        let t = prog.text(p.span).to_string();
        if !tells.contains(&t) {
            tells.push(t);
        }
    }
    let mut targets = vec![];
    collect_agents(prog, 0, f, &mut targets);
    let people: Vec<&str> = w.agents.iter().map(|a| a.name.as_str()).collect();
    let mut out = vec![];
    for t in &tells {
        for y in &targets {
            for x in &people {
                if x != y {
                    out.push((
                        format!("tell({}, {}, {})", x, y, t),
                        Some((x.to_string(), t.clone())),
                    ));
                }
            }
        }
        for x in &people {
            out.push((
                format!("announce({}, {})", x, t),
                Some((x.to_string(), t.clone())),
            ));
        }
    }
    // actions touching what the formula reads
    let mut reads = vec![];
    collect_reads(f, &mut reads);
    let read: HashSet<String> = reads
        .into_iter()
        .map(|(n, _)| n)
        .filter(|n| w.facts.contains_key(n))
        .collect();
    let mut names: Vec<&String> = w
        .actions
        .keys()
        .filter(|n| n.as_str() != "tell" && n.as_str() != "announce")
        .collect();
    names.sort();
    for n in names {
        let info = &w.actions[n];
        let mut touched = vec![];
        for e in &info.needs {
            collect_reads(e, &mut touched);
        }
        for a in &info.effects {
            collect_reads(&a.target, &mut touched);
        }
        if !touched.iter().any(|(n, _)| read.contains(n)) {
            continue;
        }
        let mut combos: Vec<Vec<String>> = vec![vec![]];
        let mut finite = true;
        for (_, ty) in &info.params {
            let Some(dom) = crate::world::domain_of(w, ty) else {
                finite = false;
                break;
            };
            let mut next = vec![];
            for c in &combos {
                for v in &dom {
                    let mut c2 = c.clone();
                    c2.push(prog.show(v));
                    next.push(c2);
                }
            }
            combos = next;
            if combos.len() > 2000 {
                finite = false;
                break;
            }
        }
        if finite {
            // too many to try them all: keep those that involve someone the formula names
            let agent_params: Vec<usize> = info
                .params
                .iter()
                .enumerate()
                .filter(|(_, (_, t))| matches!(t, crate::world::Ty::Group(_)))
                .map(|(i, _)| i)
                .collect();
            let many = combos.len() > 60 && !agent_params.is_empty() && !targets.is_empty();
            for c in combos {
                if many && !agent_params.iter().any(|&i| targets.contains(&c[i])) {
                    continue;
                }
                out.push((format!("{}({})", n, c.join(", ")), None));
            }
        }
    }
    out
}

pub fn how(
    load: Load,
    file: &str,
    src: &str,
    given: &HashMap<String, i64>,
    formula: &str,
    by: Option<&str>,
    max: usize,
) -> Result<String, String> {
    let (prog, qs) = crate::load_with(file, src, given, &[formula.to_string()])?;
    if prog.worlds.len() > 1 {
        return Err("`ken how` works on one-world stories for now".into());
    }
    let p = place(src, &prog, by)?;
    let when = if p.at == "end" {
        "at the end".to_string()
    } else {
        format!("just before {}", p.at)
    };
    let base = with_event(src, &p, None, formula);
    let (holds, base_errs) = trial(load, file, &base, given, formula)
        .ok_or("the story doesn't load with the question added")?;
    if holds {
        return Ok(format!("`{}` already holds {}.\n", formula, when));
    }
    let mut cands = candidates(&prog, &qs[0]);
    // an honest teller says only what they believe: weed out the rest first, from
    // one run of the story as it stands
    let sayers: Vec<(String, String)> = cands.iter().filter_map(|c| c.1.clone()).collect();
    if !sayers.is_empty() {
        let mut qtext = vec![];
        for (x, t) in &sayers {
            qtext.push(format!("{} believes ({})", x, t));
            qtext.push(format!("honest({})", x));
        }
        let (bp, bq) = crate::load_with(file, src, given, &qtext)?;
        let checker = Checker::new(&bp, Engine::Explicit);
        checker.check();
        let w = &bp.worlds[0];
        let step = match by {
            Some(l) => w.label_index[l] - 1,
            None => w.steps.len() - 1,
        };
        let mut ok: HashMap<(String, String), bool> = HashMap::new();
        for (i, (x, t)) in sayers.iter().enumerate() {
            let believes = checker.eval_formula(0, step, &bq[2 * i]).ok().flatten();
            let honest = checker.eval_formula(0, step, &bq[2 * i + 1]).ok().flatten();
            // unknown (the run stopped early): keep it
            ok.insert(
                (x.clone(), t.clone()),
                believes != Some(false) || honest == Some(false),
            );
        }
        cands.retain(|c| c.1.as_ref().map(|k| ok[k]).unwrap_or(true));
    }
    if cands.is_empty() {
        return Ok(format!(
            "Nothing to try: no one who could say it, and no action that touches what `{}` reads.\n",
            formula
        ));
    }
    let n = cands.len();
    let threads = std::thread::available_parallelism()
        .map(|x| x.get())
        .unwrap_or(1)
        .min(n)
        .max(1);
    // (new errors, index, candidate, the new errors)
    let mut found: Vec<(usize, usize, String, Vec<String>)> = vec![];
    std::thread::scope(|sc| {
        let hs: Vec<_> = (0..threads)
            .map(|t| {
                let (cands, p, base_errs) = (&cands, &p, &base_errs);
                sc.spawn(move || {
                    let mut out = vec![];
                    for k in (t..n).step_by(threads) {
                        let s2 = with_event(src, p, Some(&cands[k].0), formula);
                        if let Some((true, errs)) = trial(load, file, &s2, given, formula) {
                            let new: Vec<String> = errs
                                .into_iter()
                                .filter(|e| !base_errs.contains(e))
                                .collect();
                            out.push((new.len(), k, cands[k].0.clone(), new));
                        }
                    }
                    out
                })
            })
            .collect();
        for h in hs {
            found.extend(h.join().unwrap_or_default());
        }
    });
    found.sort();
    let place_word = if p.at == "end" {
        "at the end".to_string()
    } else {
        format!("before {}", p.at)
    };
    let mut out = format!(
        "To make `{}` hold {}, add one event {}:\n",
        formula, when, place_word
    );
    let clean: Vec<_> = found.iter().filter(|x| x.0 == 0).collect();
    let broken: Vec<_> = found.iter().filter(|x| x.0 > 0).collect();
    if clean.is_empty() {
        out.push_str(&format!(
            "  no single event does it without breaking something ({} tried)\n",
            n
        ));
    }
    for (_, _, c, _) in clean.iter().take(max) {
        out.push_str(&format!("  {}\n", c));
    }
    if clean.len() > max {
        out.push_str(&format!(
            "  … and {} more (--max N shows more)\n",
            clean.len() - max
        ));
    }
    if clean.is_empty() && !broken.is_empty() {
        out.push_str("These do it, but break something the story already says:\n");
        for (k, _, c, errs) in broken.iter().take(max) {
            let more = if *k > 1 {
                format!(" (and {} more)", k - 1)
            } else {
                String::new()
            };
            out.push_str(&format!(
                "  {}\n      breaks: {}{}\n",
                c,
                errs[0].replace("[@ how_added]", "[@ the new event]"),
                more
            ));
        }
    }
    Ok(out)
}
