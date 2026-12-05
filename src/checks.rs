//! Data checks. Each finding has a rule ID, a severity, and a message.

use std::collections::HashSet;

use crate::format::{py_g, py_repr, py_str_repr};
use crate::model::{Frames, Sensor, REGIONS, SIDES};
use crate::steps::{complete, Status, Step};

/// Pressure above this value gives LOG004 (kPa). The value is kept.
pub const SATURATION_KPA: f64 = 1200.0;
/// LOG002 tolerance on the sample interval, as a fraction of 1000 / rate.
pub const INTERVAL_TOL: f64 = 0.10;

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub id: String,
    pub severity: String,
    pub message: String,
}

impl Finding {
    pub fn new(id: &str, severity: &str, message: String) -> Finding {
        Finding { id: id.to_string(), severity: severity.to_string(), message }
    }
}

/// LAY001 duplicate ID, LAY002 area not positive, LAY003 unknown side or region.
pub fn check_layout(layout: &[Sensor]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut reported: HashSet<String> = HashSet::new();
    for s in layout {
        if !seen.insert(s.sensor.clone()) && reported.insert(s.sensor.clone()) {
            out.push(Finding::new("LAY001", "error", format!("duplicate sensor ID {}", s.sensor)));
        }
        if s.area_mm2 <= 0.0 {
            out.push(Finding::new(
                "LAY002",
                "error",
                format!("sensor {}: area_mm2 {} is not positive", s.sensor, py_repr(s.area_mm2)),
            ));
        }
        if !SIDES.contains(&s.side.as_str()) {
            out.push(Finding::new(
                "LAY003",
                "error",
                format!("sensor {}: unknown side {}", s.sensor, py_str_repr(&s.side)),
            ));
        }
        if !REGIONS.contains(&s.region.as_str()) {
            out.push(Finding::new(
                "LAY003",
                "error",
                format!("sensor {}: unknown region {}", s.sensor, py_str_repr(&s.region)),
            ));
        }
    }
    out
}

/// LOG001 time order, LOG002 interval, LOG003 negative, LOG004 saturated, LOG005 column match.
pub fn check_frames(frames: &Frames, layout: &[Sensor], rate: f64) -> Vec<Finding> {
    let mut out = Vec::new();
    let t = &frames.times;
    let expect = 1000.0 / rate;
    for i in 1..t.len() {
        let d = t[i] - t[i - 1];
        if d <= 0 {
            out.push(Finding::new(
                "LOG001",
                "error",
                format!("row {}: t_ms {} does not increase after {}", i + 2, t[i], t[i - 1]),
            ));
        } else if (d as f64 - expect).abs() > INTERVAL_TOL * expect {
            out.push(Finding::new(
                "LOG002",
                "error",
                format!("row {}: interval {} ms, expected {} ms", i + 2, d, py_g(expect)),
            ));
        }
    }
    let ids: HashSet<&str> = layout.iter().map(|s| s.sensor.as_str()).collect();
    for (k, name) in frames.names.iter().enumerate() {
        for (i, v) in frames.columns[k].iter().enumerate() {
            if *v < 0.0 {
                out.push(Finding::new(
                    "LOG003",
                    "error",
                    format!("row {}: sensor {} has negative pressure {}", i + 2, name, py_repr(*v)),
                ));
            } else if *v > SATURATION_KPA {
                out.push(Finding::new(
                    "LOG004",
                    "warning",
                    format!(
                        "row {}: sensor {} pressure {} kPa above {} (kept)",
                        i + 2,
                        name,
                        py_repr(*v),
                        py_g(SATURATION_KPA)
                    ),
                ));
            }
        }
        if !ids.contains(name.as_str()) {
            out.push(Finding::new("LOG005", "error", format!("frame column {} has no layout sensor", name)));
        }
    }
    for s in layout {
        if !frames.has(&s.sensor) {
            out.push(Finding::new("LOG005", "error", format!("layout sensor {} has no frame column", s.sensor)));
        }
    }
    out
}

/// STP001 clipped, STP002 short, STP003 long. These steps are left out of all metrics.
pub fn check_steps(steps: &[Step]) -> Vec<Finding> {
    let mut out = Vec::new();
    for s in steps {
        let place = format!("side {}, {}-{} ms", s.side, s.start_ms, s.end_ms);
        match s.status {
            Status::Clipped => out.push(Finding::new(
                "STP001",
                "info",
                format!("{}: step touches the file edge, left out", place),
            )),
            Status::Short => out.push(Finding::new(
                "STP002",
                "warning",
                format!("{}: contact time {:.1} ms is below 200 ms, left out", place, s.ct_ms),
            )),
            Status::Long => out.push(Finding::new(
                "STP003",
                "warning",
                format!("{}: contact time {:.1} ms is above 2000 ms, left out", place, s.ct_ms),
            )),
            Status::Ok => {}
        }
    }
    out
}

/// STP004: unequal complete-step counts; the extra steps get no pair.
pub fn stp004(n_left: usize, n_right: usize) -> Vec<Finding> {
    if n_left == n_right {
        return Vec::new();
    }
    let (extra, side) = if n_right > n_left { (n_right - n_left, "R") } else { (n_left - n_right, "L") };
    vec![Finding::new(
        "STP004",
        "warning",
        format!("{} extra {} step(s) dropped (L {}, R {})", extra, side, n_left, n_right),
    )]
}

/// All file and step checks, in report order.
pub fn run_all(layout: &[Sensor], frames: &Frames, steps: &[Step], rate: f64) -> Vec<Finding> {
    let mut out = check_layout(layout);
    out.extend(check_frames(frames, layout, rate));
    out.extend(check_steps(steps));
    out.extend(stp004(complete(steps, "L").len(), complete(steps, "R").len()));
    out
}

pub fn has_error(findings: &[Finding]) -> bool {
    findings.iter().any(|f| f.severity == "error")
}
