//! Sensor layout and frame log types.

use std::collections::HashSet;

pub const SIDES: [&str; 2] = ["L", "R"];
pub const REGIONS: [&str; 7] = [
    "heel", "midfoot", "met1", "met2_3", "met4_5", "hallux", "toes2_5",
];

/// One pressure sensor. x and y are drawing coordinates in mm; area is in mm2.
#[derive(Clone, Debug, PartialEq)]
pub struct Sensor {
    pub sensor: String,
    pub side: String,
    pub region: String,
    pub x_mm: f64,
    pub y_mm: f64,
    pub area_mm2: f64,
}

impl Sensor {
    pub fn new(sensor: &str, side: &str, region: &str, x_mm: f64, y_mm: f64, area_mm2: f64) -> Sensor {
        Sensor {
            sensor: sensor.to_string(),
            side: side.to_string(),
            region: region.to_string(),
            x_mm,
            y_mm,
            area_mm2,
        }
    }
}

/// A frame log: one time per row and one pressure column (kPa) per sensor name.
/// `columns[k]` holds the values of `names[k]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frames {
    pub times: Vec<i64>,
    pub names: Vec<String>,
    pub columns: Vec<Vec<f64>>,
}

impl Frames {
    /// The values of the first column with this name.
    pub fn column(&self, name: &str) -> Option<&Vec<f64>> {
        self.names
            .iter()
            .position(|n| n.as_str() == name)
            .map(|k| &self.columns[k])
    }

    pub fn has(&self, name: &str) -> bool {
        self.names.iter().any(|n| n.as_str() == name)
    }
}

/// Sensors without repeated IDs. The first one wins.
pub fn unique(sensors: &[Sensor]) -> Vec<Sensor> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for s in sensors {
        if seen.insert(s.sensor.clone()) {
            out.push(s.clone());
        }
    }
    out
}

/// Unique sensors of one side that have a frame column.
pub fn side_sensors(sensors: &[Sensor], side: &str, frames: &Frames) -> Vec<Sensor> {
    unique(sensors)
        .into_iter()
        .filter(|s| s.side.as_str() == side && frames.has(&s.sensor))
        .collect()
}
