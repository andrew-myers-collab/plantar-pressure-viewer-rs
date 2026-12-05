//! Peak pressure, pressure-time integrals, and contact area per complete step.

use crate::model::{side_sensors, Frames, Sensor, REGIONS, SIDES};
use crate::steps::{complete, Step};

/// A sensor counts as in contact when its peak pressure is at least this value (kPa).
pub const CONTACT_KPA: f64 = 10.0;

/// How the sensors of one foot are grouped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum By {
    Step,
    Region,
    Sensor,
}

impl By {
    pub fn parse(text: &str) -> Option<By> {
        match text {
            "step" => Some(By::Step),
            "region" => Some(By::Region),
            "sensor" => Some(By::Sensor),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            By::Step => "step",
            By::Region => "region",
            By::Sensor => "sensor",
        }
    }

    /// The word in the text report.
    pub fn label(self) -> &'static str {
        match self {
            By::Step => "foot",
            By::Region => "region",
            By::Sensor => "sensor",
        }
    }
}

/// Metrics of one sensor group over one step.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupStats {
    pub pp: f64,
    pub pti: f64,
    pub pti_fa: Option<f64>,
    pub area_mm2: f64,
}

/// One report row: a group of one foot in one complete step.
#[derive(Clone, Debug, PartialEq)]
pub struct MetricRow {
    pub side: String,
    pub step: usize,
    pub by: By,
    pub group: String,
    pub pp: f64,
    pub pti: f64,
    pub pti_fa: Option<f64>,
    pub area_mm2: f64,
}

/// Left-to-right sum, starting at zero.
pub fn sum(values: &[f64]) -> f64 {
    values.iter().fold(0.0, |acc, v| acc + *v)
}

fn peak(values: &[f64]) -> f64 {
    values.iter().fold(f64::NEG_INFINITY, |m, v| m.max(*v))
}

/// Metrics for one sensor group over frames first..=last.
/// PTI is the largest sensor sum of p x dt; PTI_fa is the force-time integral over the contact area.
pub fn group_stats(frames: &Frames, members: &[Sensor], first: usize, last: usize, dt: f64) -> GroupStats {
    let mut pp = 0.0f64;
    let mut pti = 0.0f64;
    let mut area = 0.0f64;
    let mut fti = 0.0f64; // kPa*mm2*s
    for s in members {
        let col: &[f64] = match frames.column(&s.sensor) {
            Some(c) => &c[first..=last],
            None => continue,
        };
        let pp_i = peak(col);
        pp = pp.max(pp_i);
        pti = pti.max(sum(col) * dt);
        if pp_i >= CONTACT_KPA {
            area += s.area_mm2;
        }
        fti += col.iter().fold(0.0, |acc, p| acc + *p * s.area_mm2) * dt;
    }
    let pti_fa = if area > 0.0 { Some(fti / area) } else { None };
    GroupStats { pp, pti, pti_fa, area_mm2: area }
}

fn groups(sensors: &[Sensor], by: By) -> Vec<(String, Vec<Sensor>)> {
    match by {
        By::Step => vec![("all".to_string(), sensors.to_vec())],
        By::Sensor => sensors.iter().map(|s| (s.sensor.clone(), vec![s.clone()])).collect(),
        By::Region => REGIONS
            .iter()
            .map(|r| {
                let members: Vec<Sensor> = sensors.iter().filter(|s| s.region.as_str() == *r).cloned().collect();
                (r.to_string(), members)
            })
            .filter(|g| !g.1.is_empty())
            .collect(),
    }
}

/// One row per side, complete step, and group, in that order.
pub fn compute(frames: &Frames, layout: &[Sensor], steps: &[Step], rate: f64, by: By) -> Vec<MetricRow> {
    let dt = 1.0 / rate;
    let mut rows = Vec::new();
    for side in SIDES.iter() {
        let sensors = side_sensors(layout, side, frames);
        for st in complete(steps, side) {
            for (name, members) in groups(&sensors, by) {
                let g = group_stats(frames, &members, st.first, st.last, dt);
                rows.push(MetricRow {
                    side: side.to_string(),
                    step: st.number.unwrap_or(0),
                    by,
                    group: name,
                    pp: g.pp,
                    pti: g.pti,
                    pti_fa: g.pti_fa,
                    area_mm2: g.area_mm2,
                });
            }
        }
    }
    rows
}
