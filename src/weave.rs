//! `ken weave`: fit several stories into one world.
//!
//! Same names mean the same thing: an agent in two stories is one character, and an
//! event label in two timelines is one event (the stitch between them). Types, facts,
//! actions and rules with the same name must be written the same way. The timelines
//! are merged so each story keeps its own order; between stitches, the first story's
//! events come first. `start` blocks are combined: their assignments are pooled and
//! their `seen by` lines added up (a fact hidden from someone in either story stays
//! hidden). Every story's expectations are kept, so checking the woven story checks
//! that each still holds in the shared world.

use std::collections::{HashMap, HashSet};

/// A top-level block of a story: its first line at column 0, the indented lines after
/// it, and the comment lines just above it.
#[derive(Clone)]
struct Block {
    kind: String,
    key: String,
    text: Vec<String>,
}

struct Story {
    file: String,
    header: Vec<String>,
    blocks: Vec<Block>,
}

fn indent(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

fn code_of(l: &str) -> &str {
    let mut in_str = false;
    for (i, c) in l.char_indices() {
        match c {
            '"' => in_str = !in_str,
            '#' if !in_str && !crate::fmt::segment_mark(l, i) => return &l[..i],
            _ => {}
        }
    }
    l
}

/// The text of a block with comments and layout taken out, for comparing.
fn norm(lines: &[String]) -> String {
    lines
        .iter()
        .map(|l| code_of(l).split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn ident_after(code: &str, kw: &str) -> String {
    code.trim_start()
        .strip_prefix(kw)
        .unwrap_or("")
        .trim_start()
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect()
}

fn parse_story(file: &str, src: &str) -> Result<Story, String> {
    let lines: Vec<String> = src
        .replace("\r\n", "\n")
        .lines()
        .map(|s| s.trim_end().to_string())
        .collect();
    let mut header = vec![];
    let mut i = 0;
    // the file's opening comment, up to the first blank line
    while i < lines.len() && lines[i].trim_start().starts_with('#') {
        header.push(lines[i].clone());
        i += 1;
    }
    if i < lines.len() && !lines[i].trim().is_empty() {
        // no blank line after it: it belongs to the first block
        i = 0;
        header.clear();
    }
    let mut blocks: Vec<Block> = vec![];
    let mut pending: Vec<String> = vec![];
    while i < lines.len() {
        let l = &lines[i];
        if l.trim().is_empty() {
            pending.clear();
            i += 1;
            continue;
        }
        if l.trim_start().starts_with('#') && indent(l) == 0 {
            pending.push(l.clone());
            i += 1;
            continue;
        }
        if indent(l) > 0 {
            return Err(format!(
                "{}:{}: an indented line outside any block",
                file,
                i + 1
            ));
        }
        let code = code_of(l).trim();
        let first: String = code
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        let (kind, key) = match first.as_str() {
            "agent" => ("agent".to_string(), String::new()),
            "type" => ("type".into(), ident_after(code, "type")),
            "fact" => ("fact".into(), ident_after(code, "fact")),
            "action" => ("action".into(), ident_after(code, "action")),
            "rule" => ("rule".into(), ident_after(code, "rule")),
            "private" => ("rule".into(), ident_after(code.trim_start_matches("private").trim_start(), "rule")),
            "use" => ("use".into(), code.to_string()),
            "timeline" => ("timeline".into(), String::new()),
            "telling" => ("telling".into(), String::new()),
            "expect" | "invariant" => ("expect".into(), String::new()),
            "allow" => ("allow".into(), code.to_string()),
            other => {
                return Err(format!(
                    "{}:{}: `ken weave` can't merge `{}` declarations yet (worlds, time travel and `given` stay in one story)",
                    file,
                    i + 1,
                    other
                ))
            }
        };
        let mut text = std::mem::take(&mut pending);
        text.push(l.clone());
        let mut j = i + 1;
        // the block runs on through blank lines, indented lines, and comments at the
        // margin that more of the block follows
        let more_follows = |from: usize| {
            lines[from..]
                .iter()
                .find(|l| {
                    !l.trim().is_empty() && !(indent(l) == 0 && l.trim_start().starts_with('#'))
                })
                .is_some_and(|l| indent(l) > 0)
        };
        while j < lines.len()
            && (lines[j].trim().is_empty()
                || indent(&lines[j]) > 0
                || (lines[j].starts_with('#') && more_follows(j)))
        {
            text.push(lines[j].clone());
            j += 1;
        }
        while text.last().is_some_and(|x| x.trim().is_empty()) {
            text.pop();
        }
        blocks.push(Block { kind, key, text });
        i = j;
    }
    Ok(Story {
        file: file.to_string(),
        header,
        blocks,
    })
}

/// A timeline event: its label and its lines, re-indented to sit under `timeline:`.
#[derive(Clone)]
struct Event {
    label: String,
    lines: Vec<String>,
}

fn events_of(b: &Block) -> Vec<Event> {
    let body: Vec<&String> = b
        .text
        .iter()
        .skip_while(|l| !code_of(l).trim_start().starts_with("timeline"))
        .skip(1)
        .collect();
    let ind = body
        .iter()
        .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| indent(l))
        .unwrap_or(2);
    let mut out: Vec<Event> = vec![];
    let mut pending: Vec<String> = vec![];
    for l in body {
        let li = indent(l);
        let t = l.trim_start();
        let rel = |l: &str| format!("  {}", &l[ind.min(indent(l))..]);
        if t.is_empty() {
            continue;
        }
        if li <= ind && t.starts_with('#') {
            pending.push(format!("  {}", t));
            continue;
        }
        if li == ind {
            let label: String = t
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let label = if t[label.len()..].starts_with('(') {
                // a repeated event: night(k) for k in …
                t.split(" for ").next().unwrap_or(t).trim().to_string()
            } else {
                label
            };
            let mut lines = std::mem::take(&mut pending);
            lines.push(rel(l));
            out.push(Event { label, lines });
        } else if let Some(e) = out.last_mut() {
            e.lines.push(rel(l));
        }
    }
    out
}

/// Merge the stories' event orders: each story's order is kept, and events with the
/// same label are one event. Between shared events the earlier story goes first.
fn merge_order(seqs: &[Vec<String>]) -> Result<Vec<String>, String> {
    let mut nodes: Vec<String> = vec![];
    let mut rank: HashMap<String, (usize, usize)> = HashMap::new();
    for (si, s) in seqs.iter().enumerate() {
        for (k, l) in s.iter().enumerate() {
            if !rank.contains_key(l) {
                rank.insert(l.clone(), (si, k));
                nodes.push(l.clone());
            }
        }
    }
    let mut indeg: HashMap<&str, usize> = nodes.iter().map(|n| (n.as_str(), 0)).collect();
    let mut succ: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut seen_edge: HashSet<(&str, &str)> = HashSet::new();
    for s in seqs {
        for w in s.windows(2) {
            if seen_edge.insert((&w[0], &w[1])) {
                succ.entry(&w[0]).or_default().push(&w[1]);
                *indeg.get_mut(w[1].as_str()).unwrap() += 1;
            }
        }
    }
    let mut out = vec![];
    let mut ready: Vec<&str> = nodes
        .iter()
        .map(|n| n.as_str())
        .filter(|n| indeg[n] == 0)
        .collect();
    while !ready.is_empty() {
        ready.sort_by_key(|n| std::cmp::Reverse(rank[*n]));
        let n = ready.pop().unwrap();
        out.push(n.to_string());
        for &m in succ.get(n).map(|v| v.as_slice()).unwrap_or(&[]) {
            let d = indeg.get_mut(m).unwrap();
            *d -= 1;
            if *d == 0 {
                ready.push(m);
            }
        }
    }
    if out.len() < nodes.len() {
        let stuck: Vec<&String> = nodes.iter().filter(|n| !out.contains(n)).collect();
        return Err(format!(
            "the stories put these shared events in different orders: {}",
            stuck
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Ok(out)
}

pub struct Woven {
    pub text: String,
    pub conflicts: Vec<String>,
    pub notes: Vec<String>,
    /// (first line, last line, file): where each story's expectations sit in `text`
    pub expect_lines: Vec<(usize, usize, String)>,
}

/// The agent names in an `agent` line, with the mode suffix if any.
fn agent_names(code: &str) -> (Vec<String>, String) {
    let rest = code.trim_start().strip_prefix("agent").unwrap_or("").trim();
    let (names, mode) = match rest.split_once(':') {
        Some((n, m)) => (n, m.trim().to_string()),
        None => (rest, String::new()),
    };
    (
        names
            .split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect(),
        mode,
    )
}

pub fn weave(inputs: &[(String, String)]) -> Result<Woven, String> {
    let stories: Vec<Story> = inputs
        .iter()
        .map(|(f, s)| parse_story(f, s))
        .collect::<Result<_, _>>()?;
    let mut conflicts = vec![];
    let mut notes = vec![];
    // agents: one character per name
    let mut agents: Vec<(String, String, String)> = vec![]; // (name, mode, file)
    let mut per_story_agents: Vec<HashSet<String>> = vec![];
    for st in &stories {
        let mut mine = HashSet::new();
        for b in st.blocks.iter().filter(|b| b.kind == "agent") {
            let line = b
                .text
                .iter()
                .find(|l| indent(l) == 0 && !l.trim_start().starts_with('#'))
                .unwrap();
            let code = code_of(line);
            if code.contains(" is ") || code.contains(" sees ") {
                conflicts.push(format!(
                    "{}: `ken weave` can't merge time travellers or narrators yet: {}",
                    st.file,
                    code.trim()
                ));
                continue;
            }
            let (names, mode) = agent_names(code);
            for n in names {
                mine.insert(n.clone());
                match agents.iter().find(|a| a.0 == n) {
                    Some((_, m, f)) if *m != mode => conflicts.push(format!(
                        "{} is a {} in {} but a {} in {}",
                        n,
                        if m.is_empty() { "person" } else { m },
                        f,
                        if mode.is_empty() { "person" } else { &mode },
                        st.file
                    )),
                    Some(_) => {}
                    None => agents.push((n, mode.clone(), st.file.clone())),
                }
            }
        }
        per_story_agents.push(mine);
    }
    let shared: Vec<&String> = agents
        .iter()
        .map(|a| &a.0)
        .filter(|n| per_story_agents.iter().filter(|s| s.contains(*n)).count() > 1)
        .collect();
    notes.push(format!(
        "{} characters, {} in more than one story{}",
        agents.len(),
        shared.len(),
        if shared.is_empty() {
            String::new()
        } else {
            format!(
                ": {}",
                shared
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    ));
    // declarations: the same name must say the same thing
    let mut decls: Vec<(String, Block)> = vec![]; // (file, block)
    let mut by_key: HashMap<(String, String), (String, String)> = HashMap::new(); // -> (file, norm)
    for st in &stories {
        for b in &st.blocks {
            if !["type", "fact", "action", "rule", "use", "allow"].contains(&b.kind.as_str()) {
                continue;
            }
            let k = (b.kind.clone(), b.key.clone());
            let nb = norm(&b.text);
            match by_key.get(&k) {
                Some((f, n)) if *n != nb => conflicts.push(format!(
                    "{} `{}` is written differently in {} and {}",
                    b.kind, b.key, f, st.file
                )),
                Some(_) => {}
                None => {
                    by_key.insert(k, (st.file.clone(), nb));
                    decls.push((st.file.clone(), b.clone()));
                }
            }
        }
    }
    // timelines
    let mut seqs: Vec<Vec<String>> = vec![];
    let mut events: HashMap<String, (String, Event)> = HashMap::new();
    let mut starts: Vec<(String, Event)> = vec![];
    for st in &stories {
        let mut seq = vec![];
        for b in st.blocks.iter().filter(|b| b.kind == "timeline") {
            for e in events_of(b) {
                if e.label == "start" {
                    starts.push((st.file.clone(), e));
                    continue;
                }
                seq.push(e.label.clone());
                match events.get(&e.label) {
                    Some((f, e0)) if norm(&e0.lines) != norm(&e.lines) => conflicts.push(format!(
                        "event `{}` is in {} and {}, told differently (a shared event must be written the same way)",
                        e.label, f, st.file
                    )),
                    Some(_) => {}
                    None => {
                        events.insert(e.label.clone(), (st.file.clone(), e));
                    }
                }
            }
        }
        seqs.push(seq);
    }
    let order = match merge_order(&seqs) {
        Ok(o) => o,
        Err(e) => {
            conflicts.push(e);
            vec![]
        }
    };
    let stitches: Vec<&String> = order
        .iter()
        .filter(|l| seqs.iter().filter(|s| s.contains(l)).count() > 1)
        .collect();
    notes.push(format!(
        "{} events, {} shared{}",
        order.len(),
        stitches.len(),
        if stitches.is_empty() {
            " (nothing ties the timelines together: one story's events all come first)".to_string()
        } else {
            format!(
                ": {}",
                stitches
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    ));
    // start: pooled assignments, added-up `seen by` lines
    let mut start_lines: Vec<String> = vec![];
    let mut assigned: HashMap<String, (String, String)> = HashMap::new();
    for (f, e) in &starts {
        for l in e.lines.iter().skip(1) {
            let c = code_of(l).trim();
            if c.is_empty() {
                start_lines.push(l.clone());
                continue;
            }
            if !c.starts_with("seen by") {
                if let Some((lhs, rhs)) = c.split_once('=') {
                    if !lhs.ends_with(['!', '<', '>']) {
                        let (lhs, rhs) = (lhs.trim().to_string(), rhs.trim().to_string());
                        match assigned.get(&lhs) {
                            Some((f0, r0)) if *r0 != rhs => conflicts.push(format!(
                                "`{}` starts as {} in {} but {} in {}",
                                lhs, r0, f0, rhs, f
                            )),
                            Some(_) => continue,
                            None => {
                                assigned.insert(lhs, (f.clone(), rhs));
                            }
                        }
                    }
                }
            }
            start_lines.push(l.clone());
        }
    }
    // tellings: chapters in story order
    let mut chapters: Vec<String> = vec![];
    let mut chapter_names: HashMap<String, String> = HashMap::new();
    for st in &stories {
        for b in st.blocks.iter().filter(|b| b.kind == "telling") {
            for l in b
                .text
                .iter()
                .skip_while(|l| !code_of(l).trim_start().starts_with("telling"))
                .skip(1)
            {
                let c = code_of(l).trim();
                if c.is_empty() {
                    continue;
                }
                let name: String = c
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if let Some(f) = chapter_names.get(&name) {
                    conflicts.push(format!("chapter `{}` is in {} and {}", name, f, st.file));
                }
                chapter_names.insert(name, st.file.clone());
                chapters.push(format!("  {}", l.trim_start()));
            }
        }
    }
    // write it out
    let files: Vec<&str> = stories.iter().map(|s| s.file.as_str()).collect();
    let mut out: Vec<String> = vec![format!("# Woven by `ken weave` from {}.", files.join(", "))];
    for st in &stories {
        if !st.header.is_empty() {
            out.push(String::new());
            out.push(format!("# ---- {}", st.file));
            out.extend(st.header.iter().cloned());
        }
    }
    out.push(String::new());
    let mut line = String::new();
    for (n, mode, _) in &agents {
        let piece = if mode.is_empty() {
            n.clone()
        } else {
            format!("{}: {}", n, mode)
        };
        if !mode.is_empty() {
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            out.push(format!("agent {}", piece));
            continue;
        }
        if line.len() + piece.len() > 80 {
            out.push(std::mem::take(&mut line));
        }
        line = if line.is_empty() {
            format!("agent {}", piece)
        } else {
            format!("{}, {}", line, piece)
        };
    }
    if !line.is_empty() {
        out.push(line);
    }
    let mut last_file = "";
    for (f, b) in &decls {
        if f != last_file {
            out.push(String::new());
            out.push(format!("# ---- from {}", f));
            last_file = f;
        }
        out.extend(b.text.iter().cloned());
    }
    out.push(String::new());
    out.push("timeline:".into());
    if !starts.is_empty() {
        out.push("  start:".into());
        out.extend(start_lines);
    }
    for l in &order {
        out.extend(events[l].1.lines.iter().cloned());
    }
    if !chapters.is_empty() {
        out.push(String::new());
        out.push("telling:".into());
        out.extend(chapters);
    }
    let mut expect_lines = vec![];
    for st in &stories {
        let ex: Vec<&Block> = st.blocks.iter().filter(|b| b.kind == "expect").collect();
        if ex.is_empty() {
            continue;
        }
        out.push(String::new());
        out.push(format!("# ---- expectations from {}", st.file));
        let first = out.len() + 1;
        for b in ex {
            out.extend(b.text.iter().cloned());
        }
        expect_lines.push((first, out.len(), st.file.clone()));
    }
    Ok(Woven {
        text: out.join("\n") + "\n",
        conflicts,
        notes,
        expect_lines,
    })
}
