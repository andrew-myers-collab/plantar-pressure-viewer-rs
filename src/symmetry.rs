//! Left/right symmetry index per region and step pair. Left step k pairs with right step k.

use std::collections::BTreeSet;

use crate::checks::{stp004, Finding};
use crate::metrics::MetricRow;
use crate::model::REGIONS;

/// The metric that the symmetry index compares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Metric {
    Pp,
    Pti,
    PtiFa,
}

impl Metric {
    pub fn parse(text: &str) -> Option<Metric> {
        match text {
            "pp" => Some(Metric::Pp),
            "pti" => Some(Metric::Pti),
            "pti_fa" => Some(Metric::PtiFa),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Metric::Pp => "pp",
            Metric::Pti => "pti",
            Metric::PtiFa => "pti_fa",
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Metric::Pp => "kPa",
            Metric::Pti | Metric::PtiFa => "kPa*s",
        }
    }

    pub fn value(self, row: &MetricRow) -> Option<f64> {
        match self {
            Metric::Pp => Some(row.pp),
            Metric::Pti => Some(row.pti),
            Metric::PtiFa => row.pti_fa,
        }
    }
}

/// A pair row (`pair` is Some) or the mean row of a region (`pair` is None).
#[derive(Clone, Debug, PartialEq)]
pub struct SiRow {
    pub region: String,
    pub pair: Option<usize>,
    pub x_left: Option<f64>,
    pub x_right: Option<f64>,
    pub si_pct: Option<f64>,
    pub flag: String,
}

impl SiRow {
    pub fn kind(&self) -> &'static str {
        if self.pair.is_some() {
            "pair"
        } else {
            "mean"
        }
    }
}

/// SI % = (XR - XL) / (0.5 * (XR + XL)) * 100. None when a value is missing or XR + XL = 0.
pub fn si(x_left: Option<f64>, x_right: Option<f64>) -> Option<f64> {
    let (xl, xr) = match (x_left, x_right) {
        (Some(l), Some(r)) => (l, r),
        _ => return None,
    };
    let total = xr + xl;
    if total == 0.0 {
        return None;
    }
    Some((xr - xl) / (0.5 * total) * 100.0)
}

fn lookup(rows: &[MetricRow], metric: Metric, side: &str, step: usize, group: &str) -> Option<f64> {
    rows.iter()
        .rev()
        .find(|r| r.side.as_str() == side && r.step == step && r.group.as_str() == group)
        .and_then(|r| metric.value(r))
}

fn step_count(rows: &[MetricRow], side: &str) -> usize {
    let steps: BTreeSet<usize> = rows.iter().filter(|r| r.side.as_str() == side).map(|r| r.step).collect();
    steps.len()
}

/// SI rows per region (pairs, then the mean) and the findings STP004 and ASY001.
/// `region_rows` come from `metrics::compute` with `By::Region`.
pub fn compute(region_rows: &[MetricRow], metric: Metric, limit: f64) -> (Vec<SiRow>, Vec<Finding>) {
    let n_left = step_count(region_rows, "L");
    let n_right = step_count(region_rows, "R");
    let mut findings = stp004(n_left, n_right);
    let pairs = n_left.min(n_right);
    let mut rows = Vec::new();
    for g in REGIONS.iter() {
        if !region_rows.iter().any(|r| r.group.as_str() == *g) {
            continue;
        }
        let mut sis: Vec<f64> = Vec::new();
        for k in 1..=pairs {
            let xl = lookup(region_rows, metric, "L", k, g);
            let xr = lookup(region_rows, metric, "R", k, g);
            let v = si(xl, xr);
            rows.push(SiRow {
                region: g.to_string(),
                pair: Some(k),
                x_left: xl,
                x_right: xr,
                si_pct: v,
                flag: String::new(),
            });
            if let Some(x) = v {
                sis.push(x);
            }
        }
        let mean = if sis.is_empty() {
            None
        } else {
            Some(sis.iter().fold(0.0, |acc, x| acc + *x) / sis.len() as f64)
        };
        let beyond = match mean {
            Some(m) => m.abs() > limit,
            None => false,
        };
        let flag = if beyond { "ASY001".to_string() } else { String::new() };
        rows.push(SiRow {
            region: g.to_string(),
            pair: None,
            x_left: None,
            x_right: None,
            si_pct: mean,
            flag,
        });
        if beyond {
            findings.push(Finding::new(
                "ASY001",
                "warning",
                format!(
                    "region {}: mean SI {:+.1}% is beyond the limit of {:.1}%",
                    g,
                    mean.unwrap_or(0.0),
                    limit
                ),
            ));
        }
    }
    (rows, findings)
}
