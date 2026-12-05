//! Text, CSV, and JSON reports. Field names, order, and rounding follow the original tool.

use crate::checks::Finding;
use crate::format::{csv_text, fixed, opt_fixed, signed_pct, Json};
use crate::metrics::MetricRow;
use crate::steps::Step;
use crate::symmetry::{Metric, SiRow};

fn join_lines(lines: Vec<String>) -> String {
    lines.join("\n")
}

// ---- findings ----

pub fn findings_text(findings: &[Finding]) -> String {
    join_lines(
        findings
            .iter()
            .map(|f| format!("{}  {}  {}", f.id, f.severity, f.message))
            .collect(),
    )
}

pub fn findings_csv(findings: &[Finding]) -> String {
    let rows: Vec<Vec<String>> = findings
        .iter()
        .map(|f| vec![f.id.clone(), f.severity.clone(), f.message.clone()])
        .collect();
    csv_text(&["id", "severity", "message"], &rows)
}

pub fn findings_json(findings: &[Finding]) -> Json {
    Json::List(
        findings
            .iter()
            .map(|f| {
                Json::Obj(vec![
                    ("id".to_string(), Json::str(&f.id)),
                    ("severity".to_string(), Json::str(&f.severity)),
                    ("message".to_string(), Json::str(&f.message)),
                ])
            })
            .collect(),
    )
}

// ---- steps ----

pub fn steps_text(steps: &[Step]) -> String {
    join_lines(
        steps
            .iter()
            .map(|s| {
                let num = match s.number {
                    Some(n) => n.to_string(),
                    None => "-".to_string(),
                };
                format!(
                    "{}  step {}  start {} ms  end {} ms  CT {} ms  peak {} N  {}",
                    s.side,
                    num,
                    s.start_ms,
                    s.end_ms,
                    fixed(s.ct_ms, 1),
                    fixed(s.peak_n, 1),
                    s.status.as_str()
                )
            })
            .collect(),
    )
}

pub fn steps_csv(steps: &[Step]) -> String {
    if steps.is_empty() {
        return csv_text(&["side"], &[]);
    }
    let rows: Vec<Vec<String>> = steps
        .iter()
        .map(|s| {
            vec![
                s.side.clone(),
                s.number.map(|n| n.to_string()).unwrap_or_default(),
                s.start_ms.to_string(),
                s.end_ms.to_string(),
                fixed(s.ct_ms, 1),
                fixed(s.peak_n, 1),
                s.status.as_str().to_string(),
            ]
        })
        .collect();
    csv_text(&["side", "step", "start_ms", "end_ms", "ct_ms", "peak_n", "status"], &rows)
}

pub fn steps_json(steps: &[Step]) -> Json {
    Json::List(
        steps
            .iter()
            .map(|s| {
                let number = match s.number {
                    Some(n) => Json::Int(n as i64),
                    None => Json::Null,
                };
                Json::Obj(vec![
                    ("side".to_string(), Json::str(&s.side)),
                    ("step".to_string(), number),
                    ("start_ms".to_string(), Json::Int(s.start_ms)),
                    ("end_ms".to_string(), Json::Int(s.end_ms)),
                    ("ct_ms".to_string(), Json::Num(s.ct_ms)),
                    ("peak_n".to_string(), Json::Num(s.peak_n)),
                    ("status".to_string(), Json::str(s.status.as_str())),
                ])
            })
            .collect(),
    )
}

// ---- metrics ----

pub fn metrics_text(rows: &[MetricRow]) -> String {
    join_lines(
        rows.iter()
            .map(|r| {
                format!(
                    "{}  step {}  {} {:<8}  PP  {} kPa  PTI  {} kPa*s  PTI_fa  {} kPa*s  area  {} cm2",
                    r.side,
                    r.step,
                    r.by.label(),
                    r.group,
                    fixed(r.pp, 1),
                    fixed(r.pti, 1),
                    opt_fixed(r.pti_fa, 1),
                    fixed(r.area_mm2 / 100.0, 2)
                )
            })
            .collect(),
    )
}

pub const METRICS_CSV_FIELDS: [&str; 8] =
    ["side", "step", "by", "group", "pp_kpa", "pti_kpas", "pti_fa_kpas", "area_cm2"];

pub fn metrics_csv(rows: &[MetricRow]) -> String {
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            vec![
                r.side.clone(),
                r.step.to_string(),
                r.by.as_str().to_string(),
                r.group.clone(),
                fixed(r.pp, 1),
                fixed(r.pti, 1),
                opt_fixed(r.pti_fa, 1),
                fixed(r.area_mm2 / 100.0, 2),
            ]
        })
        .collect();
    csv_text(&METRICS_CSV_FIELDS, &cells)
}

pub fn metrics_json(rows: &[MetricRow]) -> Json {
    Json::List(
        rows.iter()
            .map(|r| {
                Json::Obj(vec![
                    ("side".to_string(), Json::str(&r.side)),
                    ("step".to_string(), Json::Int(r.step as i64)),
                    ("by".to_string(), Json::str(r.by.as_str())),
                    ("group".to_string(), Json::str(&r.group)),
                    ("pp_kpa".to_string(), Json::Num(r.pp)),
                    ("pti_kpas".to_string(), Json::Num(r.pti)),
                    ("pti_fa_kpas".to_string(), Json::opt_num(r.pti_fa)),
                    ("area_cm2".to_string(), Json::Num(r.area_mm2 / 100.0)),
                ])
            })
            .collect(),
    )
}

// ---- symmetry ----

/// The mean SI block: one line per region, with the ASY001 flag when set.
pub fn mean_text(rows: &[SiRow], metric: Metric) -> String {
    let mut lines = vec![format!("Mean SI, metric {}", metric.as_str())];
    for r in rows.iter().filter(|r| r.pair.is_none()) {
        let mut line = format!("{}  mean SI {}", r.region, signed_pct(r.si_pct));
        if !r.flag.is_empty() {
            line.push_str("  ");
            line.push_str(&r.flag);
        }
        lines.push(line);
    }
    join_lines(lines)
}

pub fn symmetry_text(rows: &[SiRow], metric: Metric) -> String {
    let unit = metric.unit();
    let mut lines = vec![format!(
        "SI per step pair, metric {} (positive = right larger)",
        metric.as_str()
    )];
    for r in rows {
        if let Some(k) = r.pair {
            lines.push(format!(
                "{:<8}  pair {}  L {} {}  R {} {}  SI {}",
                r.region,
                k,
                opt_fixed(r.x_left, 1),
                unit,
                opt_fixed(r.x_right, 1),
                unit,
                signed_pct(r.si_pct)
            ));
        }
    }
    lines.push(mean_text(rows, metric));
    join_lines(lines)
}

pub const SYMMETRY_CSV_FIELDS: [&str; 7] = ["kind", "region", "pair", "x_left", "x_right", "si_pct", "flag"];

fn side_cell(value: Option<f64>, is_pair: bool) -> String {
    match value {
        Some(x) => fixed(x, 1),
        None if is_pair => "n/a".to_string(),
        None => String::new(),
    }
}

pub fn symmetry_csv(rows: &[SiRow]) -> String {
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            let is_pair = r.pair.is_some();
            vec![
                r.kind().to_string(),
                r.region.clone(),
                r.pair.map(|k| k.to_string()).unwrap_or_default(),
                side_cell(r.x_left, is_pair),
                side_cell(r.x_right, is_pair),
                opt_fixed(r.si_pct, 1),
                r.flag.clone(),
            ]
        })
        .collect();
    csv_text(&SYMMETRY_CSV_FIELDS, &cells)
}

pub fn symmetry_json(rows: &[SiRow]) -> Json {
    Json::List(
        rows.iter()
            .map(|r| {
                let pair = match r.pair {
                    Some(k) => Json::Int(k as i64),
                    None => Json::str(""),
                };
                Json::Obj(vec![
                    ("kind".to_string(), Json::str(r.kind())),
                    ("region".to_string(), Json::str(&r.region)),
                    ("pair".to_string(), pair),
                    ("x_left".to_string(), Json::opt_num(r.x_left)),
                    ("x_right".to_string(), Json::opt_num(r.x_right)),
                    ("si_pct".to_string(), Json::opt_num(r.si_pct)),
                    ("flag".to_string(), Json::str(&r.flag)),
                ])
            })
            .collect(),
    )
}
