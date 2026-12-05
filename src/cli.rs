//! Command line interface. Exit codes: 0 ok, 1 error finding, 2 usage or file error.

use std::path::Path;

use crate::checks::{has_error, run_all};
use crate::io::{read_frames, read_layout};
use crate::metrics::{self, By};
use crate::report;
use crate::steps::detect;
use crate::symmetry::{self, Metric};

pub const USAGE: &str = "usage: plantar-pressure-viewer {steps,metrics,symmetry,check,demo} \
--frames FILE --layout FILE [--rate HZ] [--force-threshold N] [--format text|csv|json] [--out FILE]
  metrics  options: [--by step|region|sensor]
  symmetry options: [--metric pp|pti|pti_fa] [--si-limit PCT]
  demo     runs metrics on samples/walk_asym.csv with samples/layout.csv
Not a medical device. All data is synthetic.";

const COMMANDS: [&str; 4] = ["steps", "metrics", "symmetry", "check"];

/// What the program prints and its exit code.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub stdout: String,
    pub stderr: String,
    pub code: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Text,
    Csv,
    Json,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub command: String,
    pub frames: String,
    pub layout: String,
    pub rate: f64,
    pub force_threshold: f64,
    pub format: Format,
    pub out: Option<String>,
    pub by: By,
    pub metric: Metric,
    pub si_limit: f64,
}

impl Options {
    pub fn new(command: &str, frames: &str, layout: &str) -> Options {
        Options {
            command: command.to_string(),
            frames: frames.to_string(),
            layout: layout.to_string(),
            rate: 100.0,
            force_threshold: 20.0,
            format: Format::Text,
            out: None,
            by: By::Region,
            metric: Metric::Pp,
            si_limit: 10.0,
        }
    }
}

enum ParseError {
    Help,
    Usage(String),
}

fn usage_error(message: String) -> ParseError {
    ParseError::Usage(message)
}

fn parse_number(name: &str, value: &str) -> Result<f64, ParseError> {
    value
        .trim()
        .parse::<f64>()
        .map_err(|_| usage_error(format!("argument {}: invalid float value: '{}'", name, value)))
}

fn bad_choice(name: &str, value: &str) -> ParseError {
    usage_error(format!("argument {}: invalid choice: '{}'", name, value))
}

/// Parse `<command> [options]`. Options take a value as the next word or after "=".
pub fn parse_args(args: &[String]) -> Result<Options, String> {
    match parse(args) {
        Ok(o) => Ok(o),
        Err(ParseError::Help) => Err("help".to_string()),
        Err(ParseError::Usage(m)) => Err(m),
    }
}

fn parse(args: &[String]) -> Result<Options, ParseError> {
    let command = match args.first() {
        Some(c) => c.clone(),
        None => return Err(usage_error("a command is required".to_string())),
    };
    if command == "-h" || command == "--help" {
        return Err(ParseError::Help);
    }
    if command == "heatmap" {
        return Err(usage_error(
            "the heatmap command writes SVG and is not part of this port; use plantar-pressure-viewer".to_string(),
        ));
    }
    if !COMMANDS.contains(&command.as_str()) {
        return Err(usage_error(format!("invalid choice: '{}'", command)));
    }
    let mut o = Options::new(&command, "", "");
    let mut frames: Option<String> = None;
    let mut layout: Option<String> = None;
    let mut i = 1usize;
    while i < args.len() {
        let arg = args[i].clone();
        if arg == "-h" || arg == "--help" {
            return Err(ParseError::Help);
        }
        let (name, inline) = match arg.find('=') {
            Some(p) if arg.starts_with("--") => (arg[..p].to_string(), Some(arg[p + 1..].to_string())),
            _ => (arg.clone(), None),
        };
        let allowed = match name.as_str() {
            "--frames" | "--layout" | "--rate" | "--force-threshold" | "--format" | "--out" => true,
            "--by" => command == "metrics",
            "--metric" | "--si-limit" => command == "symmetry",
            _ => false,
        };
        if !allowed {
            return Err(usage_error(format!("unrecognized arguments: {}", arg)));
        }
        let value = match inline {
            Some(v) => v,
            None => {
                i += 1;
                match args.get(i) {
                    Some(v) => v.clone(),
                    None => return Err(usage_error(format!("argument {}: expected one argument", name))),
                }
            }
        };
        match name.as_str() {
            "--frames" => frames = Some(value),
            "--layout" => layout = Some(value),
            "--rate" => o.rate = parse_number(&name, &value)?,
            "--force-threshold" => o.force_threshold = parse_number(&name, &value)?,
            "--si-limit" => o.si_limit = parse_number(&name, &value)?,
            "--out" => o.out = Some(value),
            "--format" => {
                o.format = match value.as_str() {
                    "text" => Format::Text,
                    "csv" => Format::Csv,
                    "json" => Format::Json,
                    _ => return Err(bad_choice(&name, &value)),
                }
            }
            "--by" => {
                o.by = match By::parse(&value) {
                    Some(b) => b,
                    None => return Err(bad_choice(&name, &value)),
                }
            }
            "--metric" => {
                o.metric = match Metric::parse(&value) {
                    Some(m) => m,
                    None => return Err(bad_choice(&name, &value)),
                }
            }
            _ => {}
        }
        i += 1;
    }
    match (frames, layout) {
        (Some(f), Some(l)) => {
            o.frames = f;
            o.layout = l;
            Ok(o)
        }
        _ => Err(usage_error(
            "the following arguments are required: --frames, --layout".to_string(),
        )),
    }
}

/// Run one command line (without the program name).
pub fn run(args: &[String]) -> Outcome {
    if args.first().map(|a| a.as_str()) == Some("demo") {
        if args.len() > 1 {
            return usage_outcome(format!("unrecognized arguments: {}", args[1..].join(" ")));
        }
        return demo();
    }
    match parse(args) {
        Ok(o) => execute(&o),
        Err(ParseError::Help) => Outcome { stdout: format!("{}\n", USAGE), stderr: String::new(), code: 0 },
        Err(ParseError::Usage(m)) => usage_outcome(m),
    }
}

fn usage_outcome(message: String) -> Outcome {
    Outcome {
        stdout: String::new(),
        stderr: format!("{}\nerror: {}\n", USAGE, message),
        code: 2,
    }
}

fn sample(name: &str) -> String {
    let local = format!("samples/{}", name);
    if Path::new(&local).exists() {
        local
    } else {
        format!("{}/samples/{}", env!("CARGO_MANIFEST_DIR"), name)
    }
}

/// The demo: the metrics command on the asymmetric sample walk, as the original CI demo runs it.
pub fn demo() -> Outcome {
    let o = Options::new("metrics", &sample("walk_asym.csv"), &sample("layout.csv"));
    execute(&o)
}

/// Run parsed options. File and value errors give exit code 2.
pub fn execute(o: &Options) -> Outcome {
    match execute_inner(o) {
        Ok(out) => out,
        Err(message) => Outcome {
            stdout: String::new(),
            stderr: format!("error: {}\n", message),
            code: 2,
        },
    }
}

fn execute_inner(o: &Options) -> Result<Outcome, String> {
    let layout = read_layout(&o.layout)?;
    let frames = read_frames(&o.frames)?;
    if o.rate == 0.0 {
        return Err("--rate must not be 0".to_string());
    }
    let steps = detect(&frames, &layout, o.rate, o.force_threshold);
    let findings = run_all(&layout, &frames, &steps, o.rate);
    let bad = has_error(&findings);
    let mut out = Outcome::default();

    if o.command == "check" {
        let content = match o.format {
            Format::Text => report::findings_text(&findings),
            Format::Csv => report::findings_csv(&findings),
            Format::Json => report::findings_json(&findings).pretty(),
        };
        emit(o, &content, &mut out);
        if out.code == 0 && bad {
            out.code = 1;
        }
        return Ok(out);
    }
    if bad {
        out.stderr = format!(
            "{}\nErrors found. Fix the input files or run the check command.\n",
            report::findings_text(&findings)
        );
        out.code = 1;
        return Ok(out);
    }
    if !findings.is_empty() {
        out.stderr.push_str(&report::findings_text(&findings));
        out.stderr.push('\n');
    }

    let content = match o.command.as_str() {
        "steps" => match o.format {
            Format::Text => report::steps_text(&steps),
            Format::Csv => report::steps_csv(&steps),
            Format::Json => report::steps_json(&steps).pretty(),
        },
        "metrics" => {
            let rows = metrics::compute(&frames, &layout, &steps, o.rate, o.by);
            match o.format {
                Format::Text => {
                    let region_rows = if o.by == By::Region {
                        rows.clone()
                    } else {
                        metrics::compute(&frames, &layout, &steps, o.rate, By::Region)
                    };
                    // The mean SI block always uses pp and the default limit of 10.0 %.
                    let (si_rows, _) = symmetry::compute(&region_rows, Metric::Pp, 10.0);
                    format!(
                        "{}\n\n{}",
                        report::metrics_text(&rows),
                        report::mean_text(&si_rows, Metric::Pp)
                    )
                }
                Format::Csv => report::metrics_csv(&rows),
                Format::Json => report::metrics_json(&rows).pretty(),
            }
        }
        "symmetry" => {
            let region_rows = metrics::compute(&frames, &layout, &steps, o.rate, By::Region);
            let (rows, sym_findings) = symmetry::compute(&region_rows, o.metric, o.si_limit);
            let extra: Vec<_> = sym_findings.into_iter().filter(|f| f.id != "ASY001").collect();
            if !extra.is_empty() {
                out.stderr.push_str(&report::findings_text(&extra));
                out.stderr.push('\n');
            }
            match o.format {
                Format::Text => report::symmetry_text(&rows, o.metric),
                Format::Csv => report::symmetry_csv(&rows),
                Format::Json => report::symmetry_json(&rows).pretty(),
            }
        }
        _ => String::new(),
    };
    emit(o, &content, &mut out);
    Ok(out)
}

// Write to --out, or to stdout with one final line end. Empty text prints nothing.
fn emit(o: &Options, content: &str, out: &mut Outcome) {
    match &o.out {
        Some(path) => {
            let text = if content.is_empty() || content.ends_with('\n') {
                content.to_string()
            } else {
                format!("{}\n", content)
            };
            if let Err(e) = std::fs::write(path, text) {
                out.stderr.push_str(&format!("error: {}: {}\n", path, e));
                out.code = 2;
            }
        }
        None => {
            if !content.is_empty() {
                out.stdout.push_str(content);
                out.stdout.push('\n');
            }
        }
    }
}
