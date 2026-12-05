//! Step detection from the total force of each foot.

use crate::model::{side_sensors, Frames, Sensor, SIDES};

pub const SHORT_MS: f64 = 200.0;
pub const LONG_MS: f64 = 2000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    Ok,
    Clipped,
    Short,
    Long,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Clipped => "clipped",
            Status::Short => "short",
            Status::Long => "long",
        }
    }
}

/// One loaded run of frames for one foot. `number` is set for complete steps only.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub side: String,
    pub number: Option<usize>,
    pub first: usize,
    pub last: usize,
    pub start_ms: i64,
    pub end_ms: i64,
    pub ct_ms: f64,
    pub peak_n: f64,
    pub status: Status,
}

/// Total force in N per frame. F_i = p_i * a_i * 0.001 (kPa * mm2 = mN).
pub fn side_force(frames: &Frames, sensors: &[Sensor]) -> Vec<f64> {
    let cols: Vec<(&Vec<f64>, f64)> = sensors
        .iter()
        .filter_map(|s| frames.column(&s.sensor).map(|c| (c, s.area_mm2)))
        .collect();
    (0..frames.times.len())
        .map(|i| cols.iter().fold(0.0, |acc, pair| acc + pair.0[i] * pair.1) / 1000.0)
        .collect()
}

/// Maximal runs (first, last) where the force is at or above the threshold.
pub fn loaded_runs(force: &[f64], threshold: f64) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut start: Option<usize> = None;
    for (i, f) in force.iter().enumerate() {
        if *f >= threshold {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start {
            runs.push((s, i - 1));
            start = None;
        }
    }
    if let Some(s) = start {
        runs.push((s, force.len() - 1));
    }
    runs
}

/// Find the steps of the left foot, then of the right foot.
pub fn detect(frames: &Frames, layout: &[Sensor], rate: f64, threshold: f64) -> Vec<Step> {
    let n = frames.times.len();
    let frame_ms = 1000.0 / rate;
    let mut steps = Vec::new();
    for side in SIDES.iter() {
        let force = side_force(frames, &side_sensors(layout, side, frames));
        let mut number = 0usize;
        for (first, last) in loaded_runs(&force, threshold) {
            let t0 = frames.times[first];
            let t1 = frames.times[last];
            let ct = (t1 - t0) as f64 + frame_ms;
            let status = if first == 0 || last + 1 == n {
                Status::Clipped
            } else if ct < SHORT_MS {
                Status::Short
            } else if ct > LONG_MS {
                Status::Long
            } else {
                Status::Ok
            };
            let num = if status == Status::Ok {
                number += 1;
                Some(number)
            } else {
                None
            };
            let peak = force[first..=last].iter().fold(f64::NEG_INFINITY, |m, v| m.max(*v));
            steps.push(Step {
                side: side.to_string(),
                number: num,
                first,
                last,
                start_ms: t0,
                end_ms: t1,
                ct_ms: ct,
                peak_n: peak,
                status,
            });
        }
    }
    steps
}

/// Complete steps of one side, in order.
pub fn complete(steps: &[Step], side: &str) -> Vec<Step> {
    steps
        .iter()
        .filter(|s| s.status == Status::Ok && s.side.as_str() == side)
        .cloned()
        .collect()
}
