//! Ken: worlds, agents, events and beliefs, with a consistency checker.

mod ast;
mod bdd;
mod check;
mod engine;
mod eval;
mod fmt;
mod foreign;
mod how;
mod json;
mod kripke;
mod lexer;
mod libs;
mod limits;
mod mind;
mod parser;
mod reader;
mod state;
mod symbolic;
mod tools;
mod value;
mod weave;
mod world;

use state::Level;
use std::collections::HashMap;
use std::process::ExitCode;

pub fn load(file: &str, src: &str, given: &HashMap<String, i64>) -> Result<world::Program, String> {
    load_with(file, src, given, &[]).map(|(p, _)| p)
}

/// Load a program, plus extra formulas (questions) parsed in its context.
pub fn load_with(
    file: &str,
    src: &str,
    given: &HashMap<String, i64>,
    queries: &[String],
) -> Result<(world::Program, Vec<ast::E>), String> {
    let toks = lexer::lex(src).map_err(|(l, m)| format!("{}:{}: {}", file, l, m))?;
    parser::WORLD_NAMES.with(|w| *w.borrow_mut() = parser::scan_world_names(&toks));
    let aliases = parser::scan_aliases(&toks);
    parser::ALIASES.with(|a| *a.borrow_mut() = aliases.clone());
    let mut p = parser::Parser::new(toks, src);
    let decls = p
        .parse_file()
        .map_err(|(l, m)| format!("{}:{}: {}", file, l, m))?;
    // the prelude's and the questions' text is appended to the source so spans stay printable
    let full = format!("{}\n{}", src, world::PRELUDE);
    let offset = src.len() + 1;
    let mut ptoks = lexer::lex(world::PRELUDE).map_err(|(l, m)| format!("prelude:{}: {}", l, m))?;
    for t in ptoks.iter_mut() {
        t.start += offset;
        t.end += offset;
        t.line = 0;
    }
    let prelude = {
        let mut pp = parser::Parser::new(ptoks, &full);
        pp.parse_file()
            .map_err(|(l, m)| format!("prelude:{}: {}", l, m))?
    };
    // libraries
    let dir = std::path::Path::new(file).parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let mut loader = libs::Loader::new(full);
    let (decls, lib_decls) = loader.resolve(decls, &dir).map_err(|m| format!("{}: {}", file, m))?;
    let mut full = loader.full;
    parser::ALIASES.with(|a| *a.borrow_mut() = aliases.clone());
    let mut qs = vec![];
    for q in queries {
        full.push('\n');
        let off = full.len();
        full.push_str(q);
        let mut qt = lexer::lex(q).map_err(|(_, m)| format!("in `{}`: {}", q, m))?;
        for t in qt.iter_mut() {
            t.start += off;
            t.end += off;
            t.line = 0;
        }
        let mut qp = parser::Parser::new(qt, &full);
        let e = qp.expr().map_err(|(_, m)| format!("in `{}`: {}", q, m))?;
        qp.end_of_input()
            .map_err(|(_, m)| format!("in `{}`: {}", q, m))?;
        qs.push(e);
    }
    let prog = world::compile(file, &full, decls, prelude, lib_decls, given).map_err(|(l, m)| {
        if l > 0 {
            format!("{}:{}: {}", file, l, m)
        } else {
            format!("{}: {}", file, m)
        }
    })?;
    Ok((prog, qs))
}

const USAGE: &str = "usage:
  ken check    FILE [options]                 check a story
  ken why      FILE EVENT \"A believes …\"      why someone believes something then
  ken who      FILE EVENT \"…\"                 who knows, believes, or could work it out
  ken whatif   FILE --drop EVENT              what changes if an event never happened
  ken whatif   FILE --move EVENT --after EVENT
  ken suggest  FILE                           events that would fix failing expectations
  ken timeline FILE [--html OUT.html]         who believes what, step by step
  ken mind     FILE AGENT [--at EVENT]        what one person knows, believes, suspects
                                              and wants at each step
  ken limits   FILE [AGENT] [--at EVENT]      what the story forces each person to know,
               [--about AGENT] [--all]        and what it forbids them from knowing
  ken reader   FILE [--at CHAPTER] [--all]    what the reader knows, chapter by chapter,
                                              told as the story's `telling:` gives it
  ken how      FILE \"…\" [--by EVENT]          one new event that would make it true
  ken weave    FILE FILE… [--out OUT.ken]     fit several stories into one world
  ken init     [FILE]                         start a new story (default story.ken)
  ken fmt      FILE… [--check]                tidy layout; never changes meaning
  ken watch    [COMMAND] FILE [args]          rerun a command (default check) on save
  ken guide    [--spec]                       how to write a story (--spec: the whole language)
options: --given name=value,...  --engine auto|explicit|symbolic  --quiet  --world NAME
         --json   machine-readable output (one JSON object on stdout), for agents";

fn usage() -> ExitCode {
    eprintln!("{}", USAGE);
    ExitCode::from(2)
}

struct Opts {
    cmd: String,
    pos: Vec<String>,
    given: HashMap<String, i64>,
    quiet: bool,
    engine: check::Engine,
    world: Option<String>,
    html: Option<String>,
    drop: Option<String>,
    mv: Option<String>,
    after: Option<String>,
    max: usize,
    json: bool,
    at: Option<String>,
    about: Option<String>,
    all: bool,
    by: Option<String>,
    out: Option<String>,
    check_only: bool,
}

fn parse_args(args: &[String]) -> Result<Opts, ()> {
    let mut it = args.iter().peekable();
    let cmds = [
        "check", "why", "who", "whatif", "suggest", "timeline", "mind", "limits", "reader", "how",
        "weave", "init", "fmt",
    ];
    let cmd = match it.peek().map(|s| s.as_str()) {
        Some(c) if cmds.contains(&c) => {
            it.next();
            c.to_string()
        }
        _ => "check".into(),
    };
    let mut o = Opts {
        cmd,
        pos: vec![],
        given: HashMap::new(),
        quiet: false,
        engine: check::Engine::Auto,
        world: None,
        html: None,
        drop: None,
        mv: None,
        after: None,
        max: 5,
        json: false,
        at: None,
        about: None,
        all: false,
        by: None,
        out: None,
        check_only: false,
    };
    while let Some(a) = it.next() {
        match a.as_str() {
            "--given" => {
                let v = it.next().ok_or(())?;
                for kv in v.split(',') {
                    let (k, v) = kv.split_once('=').ok_or(())?;
                    let n = v.trim().parse::<i64>().map_err(|_| ())?;
                    o.given.insert(k.trim().to_string(), n);
                }
            }
            "--quiet" | "-q" => o.quiet = true,
            "--engine" => {
                o.engine = match it.next().map(|s| s.as_str()) {
                    Some("auto") => check::Engine::Auto,
                    Some("explicit") => check::Engine::Explicit,
                    Some("symbolic") => check::Engine::Symbolic,
                    _ => return Err(()),
                }
            }
            "--world" => o.world = Some(it.next().ok_or(())?.clone()),
            "--html" => o.html = Some(it.next().ok_or(())?.clone()),
            "--drop" => o.drop = Some(it.next().ok_or(())?.clone()),
            "--move" => o.mv = Some(it.next().ok_or(())?.clone()),
            "--after" => o.after = Some(it.next().ok_or(())?.clone()),
            "--json" => o.json = true,
            "--at" => o.at = Some(it.next().ok_or(())?.clone()),
            "--about" => o.about = Some(it.next().ok_or(())?.clone()),
            "--all" => o.all = true,
            "--by" => o.by = Some(it.next().ok_or(())?.clone()),
            "--out" | "-o" => o.out = Some(it.next().ok_or(())?.clone()),
            "--check" => o.check_only = true,
            "--max" => o.max = it.next().ok_or(())?.parse().map_err(|_| ())?,
            "-h" | "--help" => return Err(()),
            p => o.pos.push(p.to_string()),
        }
    }
    Ok(o)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("ken {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.first().map(|s| s.as_str()) == Some("watch") {
        return watch(&args[1..]);
    }
    if args.first().map(|s| s.as_str()) == Some("guide") {
        let spec = args[1..].iter().any(|a| a == "--spec");
        print!("{}", if spec { SPEC } else { GUIDE });
        return ExitCode::SUCCESS;
    }
    let Ok(o) = parse_args(&args) else {
        return usage();
    };
    // commands on files that may not exist yet, or on several files
    match o.cmd.as_str() {
        "init" => return init(o.pos.first().map(|s| s.as_str()).unwrap_or("story.ken")),
        "fmt" => return fmt_cmd(&o),
        "weave" => return weave_cmd(&o),
        _ => {}
    }
    let Some(file) = o.pos.first().cloned() else {
        return usage();
    };
    let src = match std::fs::read_to_string(&file) {
        Ok(s) => s,
        Err(e) => {
            if o.json {
                print!("{}", json::obj(vec![("error", json::s(format!("{}: {}", file, e)))]).to_line());
            } else {
                eprintln!("{}: {}", file, e);
            }
            return ExitCode::from(2);
        }
    };
    let result = match o.cmd.as_str() {
        "check" => return run_check(&file, &src, &o),
        "why" | "who" => ask(&file, &src, &o),
        "whatif" => {
            tools::parse_change(o.drop.clone(), o.mv.clone(), o.after.clone()).and_then(|c| {
                let given = o.given.clone();
                let f = file.clone();
                tools::whatif(&move |s: &str| load(&f, s, &given), &src, o.engine, &c)
            })
        }
        "suggest" => {
            let given = o.given.clone();
            let f = file.clone();
            tools::suggest(&move |s: &str| load(&f, s, &given), &src, o.engine, o.max)
        }
        "timeline" => timeline(&file, &src, &o),
        "mind" => mind_cmd(&file, &src, &o),
        "limits" => limits_cmd(&file, &src, &o),
        "reader" => reader_cmd(&file, &src, &o),
        "how" => {
            if o.pos.len() != 2 {
                Err("`ken how` needs a file and a formula in quotes, e.g. `ken how story.ken \"Ann knows key\"`".into())
            } else {
                how::how(load, &file, &src, &o.given, &o.pos[1], o.by.as_deref(), o.max)
            }
        }
        _ => return usage(),
    };
    // commands that build their own JSON say so by starting with '{'
    match result {
        Ok(text) if o.json && !text.starts_with('{') => {
            print!("{}", json::obj(vec![("text", json::s(text))]).to_line());
            ExitCode::SUCCESS
        }
        Ok(text) => {
            print!("{}", text);
            ExitCode::SUCCESS
        }
        Err(e) if o.json => {
            print!("{}", json::obj(vec![("error", json::s(e))]).to_line());
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("error: {}", e);
            ExitCode::from(1)
        }
    }
}

fn ask(file: &str, src: &str, o: &Opts) -> Result<String, String> {
    if o.pos.len() != 3 {
        return Err(format!(
            "`ken {}` needs a file, an event and a formula in quotes",
            o.cmd
        ));
    }
    let (prog, qs) = load_with(file, src, &o.given, &[o.pos[2].clone()])?;
    let spec = match &o.world {
        Some(w) if !o.pos[1].contains('.') => format!("{}.{}", w, o.pos[1]),
        _ => o.pos[1].clone(),
    };
    let (wid, step) = tools::find_step(&prog, &spec)?;
    // `why` needs the history that only the explicit engine keeps
    let engine = if o.cmd == "why" {
        check::Engine::Explicit
    } else {
        o.engine
    };
    let checker = check::Checker::new(&prog, engine);
    checker.check();
    if o.cmd == "why" {
        tools::why(&prog, &checker, wid, step, &qs[0])
    } else {
        tools::who(&prog, &checker, wid, step, &qs[0])
    }
}

fn timeline(file: &str, src: &str, o: &Opts) -> Result<String, String> {
    let prog = load(file, src, &o.given)?;
    let only = match &o.world {
        Some(w) => Some(prog.world_by_name(w).ok_or(format!("no world '{}'", w))?),
        None => None,
    };
    let checker = check::Checker::new(&prog, check::Engine::Explicit);
    checker.check();
    let grids = tools::timeline(&prog, &checker, only);
    if o.json {
        return Ok(json::obj(vec![("facts", tools::timeline_json(&grids))]).to_line());
    }
    match &o.html {
        Some(out) => {
            std::fs::write(out, tools::timeline_html(file, &grids))
                .map_err(|e| format!("{}: {}", out, e))?;
            Ok(format!("wrote {}\n", out))
        }
        None => Ok(tools::timeline_text(&grids)),
    }
}

fn mind_cmd(file: &str, src: &str, o: &Opts) -> Result<String, String> {
    if o.pos.len() != 2 {
        return Err("`ken mind` needs a file and an agent, e.g. `ken mind story.ken Ann`".into());
    }
    let prog = load(file, src, &o.given)?;
    let m = mind::mind(&prog, file, &o.pos[1], o.world.as_deref())?;
    let at = match &o.at {
        Some(l) => Some(
            m.steps
                .iter()
                .position(|s| &s.label == l)
                .ok_or(format!("no event '{}' in world '{}'", l, m.world))?,
        ),
        None => None,
    };
    Ok(if o.json {
        mind::json(&m, at).to_line()
    } else {
        mind::text(&m, at)
    })
}

fn limits_cmd(file: &str, src: &str, o: &Opts) -> Result<String, String> {
    if o.pos.len() > 2 {
        return Err("`ken limits` takes a file and at most one agent".into());
    }
    let prog = load(file, src, &o.given)?;
    let r = limits::limits(
        &prog,
        file,
        o.pos.get(1).map(|s| s.as_str()),
        o.world.as_deref(),
        o.about.as_deref(),
    )?;
    let at = match &o.at {
        Some(l) => Some(
            r.labels
                .iter()
                .position(|x| x == l)
                .ok_or(format!("no event '{}' in world '{}'", l, r.world))?,
        ),
        None => None,
    };
    Ok(match (o.json, at) {
        (true, _) => limits::json(&r, at, o.all).to_line(),
        (false, Some(t)) => limits::text_at(&r, t, o.all),
        (false, None) => limits::text(&r, o.all),
    })
}

fn run_check(file: &str, src: &str, o: &Opts) -> ExitCode {
    let prog = match load(file, src, &o.given) {
        Ok(p) => p,
        Err(e) => {
            if o.json {
                print!("{}", json::obj(vec![("error", json::s(e))]).to_line());
            } else {
                eprintln!("error: {}", e);
            }
            return ExitCode::from(1);
        }
    };
    let checker = check::Checker::new(&prog, o.engine);
    let report = checker.check();
    let mut errors = 0;
    let mut warnings = 0;
    let multi = prog.worlds.len() > 1;
    if o.json {
        let mut ds = vec![];
        for d in &report.diags {
            match d.level {
                Level::Error => errors += 1,
                Level::Warning => warnings += 1,
                Level::Note => {}
            }
            if o.quiet && d.level == Level::Note {
                continue;
            }
            ds.push(json::obj(vec![
                (
                    "level",
                    json::s(match d.level {
                        Level::Error => "error",
                        Level::Warning => "warning",
                        Level::Note => "note",
                    }),
                ),
                ("line", json::J::Num(d.line as i64)),
                ("world", json::s(d.world.clone())),
                ("at", d.at.clone().map(json::J::Str).unwrap_or(json::J::Null)),
                ("message", json::s(d.msg.clone())),
            ]));
        }
        let out = json::obj(vec![
            ("file", json::s(file)),
            ("ok", json::J::Bool(errors == 0 && report.failed == 0)),
            ("passed", json::J::Num(report.passed as i64)),
            ("failed", json::J::Num(report.failed as i64)),
            ("errors", json::J::Num(errors as i64)),
            ("warnings", json::J::Num(warnings as i64)),
            ("diagnostics", json::J::Arr(ds)),
        ]);
        print!("{}", out.to_line());
        return if errors > 0 { ExitCode::from(1) } else { ExitCode::SUCCESS };
    }
    for d in &report.diags {
        let tag = match d.level {
            Level::Error => {
                errors += 1;
                "error"
            }
            Level::Warning => {
                warnings += 1;
                "warning"
            }
            Level::Note => "note",
        };
        if o.quiet && d.level == Level::Note {
            continue;
        }
        let place = match (&d.at, multi) {
            (Some(at), true) => format!(" [{} @ {}]", d.world, at),
            (Some(at), false) => format!(" [@ {}]", at),
            (None, true) => format!(" [{}]", d.world),
            (None, false) => String::new(),
        };
        let loc = if d.line > 0 {
            format!("{}:{}", file, d.line)
        } else {
            file.to_string()
        };
        println!("{} {}{}: {}", tag, loc, place, d.msg);
    }
    println!(
        "{}: {} expectation(s) hold, {} failed; {} error(s), {} warning(s)",
        file, report.passed, report.failed, errors, warnings
    );
    if errors > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn reader_cmd(file: &str, src: &str, o: &Opts) -> Result<String, String> {
    if o.pos.len() != 1 {
        return Err("`ken reader` takes just a file".into());
    }
    let r = reader::reader(load, file, src, &o.given)?;
    if o.json {
        return Ok(reader::json(&r).to_line());
    }
    match &o.at {
        Some(l) => {
            let k = r
                .chapters
                .iter()
                .position(|c| &c.label == l)
                .ok_or(format!("no chapter '{}' in the telling", l))?;
            Ok(reader::text_at(&r, k))
        }
        None => Ok(reader::text(&r, o.all)),
    }
}

/// How to write a story and work with Ken, for writers and their agents.
const GUIDE: &str = include_str!("../docs/guide.md");
/// The whole language.
const SPEC: &str = include_str!("../docs/spec.md");

const INIT: &str = r#"# A new story. Check it:       ken check FILE
# What the reader learns:      ken reader FILE
# What Cat can and can't know: ken limits FILE Cat

agent Ann, Bob, Cat

fact has_key(Agent): bool = false
fact door_open: bool = false

action take_key(x: Agent)
  effect:  has_key(x) = true
  seen by: x
action open_door(x: Agent)
  needs:   has_key(x)
  effect:  door_open = true
  seen by: everyone

timeline:
  start:
    honest(Bob) = false
    seen by: Bob
    seen by: every a where a != Bob hiding honest(Bob)
  e1: take_key(Ann)
  e2: tell(Bob, Cat, not has_key(Ann))              # a lie
  e3: open_door(Ann)                                # so Ann had it all along

# the order the story is told in, and through whose eyes
telling:
  ch1 (Cat): start, e2
  ch2 (Ann): e1, e3

expect at e2:
  Cat believes not has_key(Ann)
  Ann knows has_key(Ann)
expect at e3:
  Cat knows has_key(Ann)
"#;

fn init(path: &str) -> ExitCode {
    if std::path::Path::new(path).exists() {
        eprintln!("error: {} already exists; pick another name", path);
        return ExitCode::from(1);
    }
    match std::fs::write(path, INIT.replace("FILE", path)) {
        Ok(()) => {
            println!("wrote {}: three people, a key, and a lie. Try `ken check {}`.", path, path);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {}: {}", path, e);
            ExitCode::from(1)
        }
    }
}

fn fmt_cmd(o: &Opts) -> ExitCode {
    if o.pos.is_empty() {
        return usage();
    }
    let mut code = ExitCode::SUCCESS;
    for f in &o.pos {
        let src = match std::fs::read_to_string(f) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error: {}: {}", f, e);
                code = ExitCode::from(1);
                continue;
            }
        };
        match fmt::format_checked(&src) {
            Ok(out) if out == src => {}
            Ok(out) => {
                if o.check_only {
                    println!("{} needs formatting", f);
                    code = ExitCode::from(1);
                } else if let Err(e) = std::fs::write(f, out) {
                    eprintln!("error: {}: {}", f, e);
                    code = ExitCode::from(1);
                } else {
                    println!("formatted {}", f);
                }
            }
            Err(e) => {
                eprintln!("error: {}: {}", f, e);
                code = ExitCode::from(1);
            }
        }
    }
    code
}

fn weave_cmd(o: &Opts) -> ExitCode {
    if o.pos.len() < 2 {
        eprintln!("error: `ken weave` needs at least two stories");
        return ExitCode::from(2);
    }
    let mut inputs = vec![];
    for f in &o.pos {
        match std::fs::read_to_string(f) {
            Ok(s) => inputs.push((f.clone(), s)),
            Err(e) => {
                eprintln!("error: {}: {}", f, e);
                return ExitCode::from(2);
            }
        }
    }
    let woven = match weave::weave(&inputs) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("error: {}", e);
            return ExitCode::from(1);
        }
    };
    if !woven.conflicts.is_empty() {
        eprintln!("The stories don't fit together as written:");
        for c in &woven.conflicts {
            eprintln!("  - {}", c);
        }
        return ExitCode::from(1);
    }
    // check the woven story where it will live, so libraries resolve
    let target = o.out.clone().unwrap_or_else(|| {
        std::path::Path::new(&o.pos[0])
            .with_file_name("woven.ken")
            .to_string_lossy()
            .into_owned()
    });
    let mut report = String::new();
    for n in &woven.notes {
        report.push_str(&format!("  {}\n", n));
    }
    let ok = match load(&target, &woven.text, &o.given) {
        Err(e) => {
            report.push_str(&format!("  the woven story doesn't load: {}\n", e));
            false
        }
        Ok(prog) => {
            let r = check::Checker::new(&prog, o.engine).check();
            let errors: Vec<&state::Diag> = r.diags.iter().filter(|d| d.level == Level::Error).collect();
            report.push_str(&format!(
                "  checked: {} expectation(s) hold, {} failed; {} error(s)\n",
                r.passed,
                r.failed,
                errors.len()
            ));
            for d in &errors {
                let from = woven
                    .expect_lines
                    .iter()
                    .find(|(a, b, _)| d.line >= *a && d.line <= *b)
                    .map(|x| format!("{}'s ", x.2))
                    .unwrap_or_default();
                let at = d.at.as_deref().map(|a| format!(" [@ {}]", a)).unwrap_or_default();
                report.push_str(&format!("    {}line {}{}: {}\n", from, d.line, at, d.msg));
            }
            errors.is_empty()
        }
    };
    match &o.out {
        Some(out) => {
            if let Err(e) = std::fs::write(out, &woven.text) {
                eprintln!("error: {}: {}", out, e);
                return ExitCode::from(1);
            }
            print!("wrote {}\n{}", out, report);
        }
        None => {
            print!("{}", woven.text);
            eprint!("{}", report);
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// The files a story reads: itself and the libraries it `use`s by path, recursively.
fn watched_files(file: &str) -> Vec<std::path::PathBuf> {
    let mut out: Vec<std::path::PathBuf> = vec![];
    let mut todo = vec![std::path::PathBuf::from(file)];
    while let Some(p) = todo.pop() {
        if out.contains(&p) {
            continue;
        }
        if let Ok(src) = std::fs::read_to_string(&p) {
            let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
            for l in src.lines() {
                let t = l.trim_start();
                if let Some(rest) = t.strip_prefix("use \"") {
                    if let Some(path) = rest.split('"').next() {
                        todo.push(dir.join(path));
                    }
                }
            }
        }
        out.push(p);
    }
    out
}

fn mtimes(files: &[std::path::PathBuf]) -> Vec<Option<std::time::SystemTime>> {
    files
        .iter()
        .map(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok())
        .collect()
}

/// `ken watch [COMMAND] FILE [args]`: run it, then again whenever the story (or a
/// library it uses) is saved. `--runs N` stops after N runs.
fn watch(args: &[String]) -> ExitCode {
    let mut args: Vec<String> = args.to_vec();
    let mut runs: Option<usize> = None;
    if let Some(i) = args.iter().position(|a| a == "--runs") {
        runs = args.get(i + 1).and_then(|n| n.parse().ok());
        args.drain(i..(i + 2).min(args.len()));
    }
    let cmds = ["check", "why", "who", "whatif", "suggest", "timeline", "mind", "limits", "reader", "how"];
    if !args.first().is_some_and(|a| cmds.contains(&a.as_str())) {
        args.insert(0, "check".into());
    }
    let Some(file) = args.iter().skip(1).find(|a| !a.starts_with('-')).cloned() else {
        return usage();
    };
    let Ok(exe) = std::env::current_exe() else {
        eprintln!("error: can't find the ken executable to rerun");
        return ExitCode::from(1);
    };
    let mut n = 0;
    loop {
        let files = watched_files(&file);
        let before = mtimes(&files);
        if runs.is_none() {
            print!("\x1b[2J\x1b[H");
        }
        println!("ken watch: {} (ctrl-c to stop)", args.join(" "));
        let _ = std::process::Command::new(&exe).args(&args).status();
        n += 1;
        if runs.is_some_and(|r| n >= r) {
            return ExitCode::SUCCESS;
        }
        // wait for a save, then let the editor finish writing
        loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            if mtimes(&files) != before {
                std::thread::sleep(std::time::Duration::from_millis(100));
                break;
            }
        }
    }
}

