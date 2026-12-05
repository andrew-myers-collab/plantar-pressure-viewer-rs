//! Rule and formula tests: each rule ID fires and does not fire.

use plantar_pressure_viewer::checks::{self, Finding};
use plantar_pressure_viewer::format::{self, Json};
use plantar_pressure_viewer::io;
use plantar_pressure_viewer::metrics::{self, By, MetricRow};
use plantar_pressure_viewer::model::{Frames, Sensor};
use plantar_pressure_viewer::steps::{self, Status};
use plantar_pressure_viewer::symmetry::{self, Metric};

fn ids(findings: &[Finding]) -> Vec<String> {
    findings.iter().map(|f| f.id.clone()).collect()
}

fn frames_of(times: Vec<i64>, names: &[&str], columns: Vec<Vec<f64>>) -> Frames {
    Frames {
        times,
        names: names.iter().map(|n| n.to_string()).collect(),
        columns,
    }
}

fn lay_a() -> Vec<Sensor> {
    vec![Sensor::new("A", "L", "heel", 0.0, 0.0, 100.0)]
}

/// One sensor on the left heel, 10 ms frames.
fn one_side(values: &[f64]) -> (Frames, Vec<Sensor>) {
    let times: Vec<i64> = (0..values.len()).map(|i| i as i64 * 10).collect();
    let frames = frames_of(times, &["S1"], vec![values.to_vec()]);
    (frames, vec![Sensor::new("S1", "L", "heel", 10.0, 10.0, 100.0)])
}

/// Three zero frames, n frames at p kPa (30 N on 100 mm2 at 300 kPa), three zero frames.
fn pulse(n: usize, p: f64) -> Vec<f64> {
    let mut v = vec![0.0; 3];
    v.extend(vec![p; n]);
    v.extend(vec![0.0; 3]);
    v
}

fn row(side: &str, step: usize, group: &str, pp: f64) -> MetricRow {
    MetricRow {
        side: side.to_string(),
        step,
        by: By::Region,
        group: group.to_string(),
        pp,
        pti: pp / 10.0,
        pti_fa: None,
        area_mm2: 100.0,
    }
}

// ---- layout checks ----

#[test]
fn lay001_fires_once_per_repeated_id() {
    let mut lay = lay_a();
    lay.push(lay[0].clone());
    lay.push(lay[0].clone());
    let f = checks::check_layout(&lay);
    assert_eq!(ids(&f), vec!["LAY001"]);
    assert_eq!(f[0].severity, "error");
    assert_eq!(f[0].message, "duplicate sensor ID A");
}

#[test]
fn lay001_does_not_fire_on_unique_ids() {
    let mut lay = lay_a();
    lay.push(Sensor::new("B", "R", "heel", 0.0, 0.0, 100.0));
    assert!(checks::check_layout(&lay).is_empty());
}

#[test]
fn lay002_fires_on_area_not_positive() {
    let lay = vec![Sensor::new("A", "L", "heel", 0.0, 0.0, 0.0)];
    let f = checks::check_layout(&lay);
    assert_eq!(ids(&f), vec!["LAY002"]);
    assert_eq!(f[0].message, "sensor A: area_mm2 0.0 is not positive");
}

#[test]
fn lay003_fires_on_unknown_side_and_region() {
    let lay = vec![Sensor::new("A", "X", "arch", 0.0, 0.0, 100.0)];
    let f = checks::check_layout(&lay);
    assert_eq!(ids(&f), vec!["LAY003", "LAY003"]);
    assert_eq!(f[0].message, "sensor A: unknown side 'X'");
    assert_eq!(f[1].message, "sensor A: unknown region 'arch'");
}

// ---- frame checks ----

#[test]
fn log001_fires_on_repeated_time() {
    let fr = frames_of(vec![0, 10, 10, 20], &["A"], vec![vec![0.0; 4]]);
    let f = checks::check_frames(&fr, &lay_a(), 100.0);
    assert_eq!(ids(&f), vec!["LOG001"]);
    assert_eq!(f[0].message, "row 4: t_ms 10 does not increase after 10");
}

#[test]
fn log002_fires_beyond_ten_percent_only() {
    let fr = frames_of(vec![0, 10, 40, 50], &["A"], vec![vec![0.0; 4]]);
    let f = checks::check_frames(&fr, &lay_a(), 100.0);
    assert_eq!(ids(&f), vec!["LOG002"]);
    assert_eq!(f[0].message, "row 4: interval 30 ms, expected 10 ms");
    let fr = frames_of(vec![0, 10, 21, 30], &["A"], vec![vec![0.0; 4]]);
    assert!(checks::check_frames(&fr, &lay_a(), 100.0).is_empty());
}

#[test]
fn log003_fires_on_negative_pressure() {
    let fr = frames_of(vec![0, 10], &["A"], vec![vec![0.0, -5.0]]);
    let f = checks::check_frames(&fr, &lay_a(), 100.0);
    assert_eq!(ids(&f), vec!["LOG003"]);
    assert_eq!(f[0].severity, "error");
    assert_eq!(f[0].message, "row 3: sensor A has negative pressure -5.0");
}

#[test]
fn log004_is_a_warning_and_keeps_the_value() {
    let fr = frames_of(vec![0, 10], &["A"], vec![vec![0.0, 1500.0]]);
    let f = checks::check_frames(&fr, &lay_a(), 100.0);
    assert_eq!(ids(&f), vec!["LOG004"]);
    assert_eq!(f[0].severity, "warning");
    assert_eq!(f[0].message, "row 3: sensor A pressure 1500.0 kPa above 1200 (kept)");
    assert_eq!(fr.columns[0], vec![0.0, 1500.0]);
    let at_limit = frames_of(vec![0, 10], &["A"], vec![vec![0.0, 1200.0]]);
    assert!(checks::check_frames(&at_limit, &lay_a(), 100.0).is_empty());
}

#[test]
fn log005_fires_on_extra_and_missing_columns() {
    let fr = frames_of(vec![0, 10], &["A", "Z"], vec![vec![0.0; 2], vec![0.0; 2]]);
    let f = checks::check_frames(&fr, &lay_a(), 100.0);
    assert_eq!(ids(&f), vec!["LOG005"]);
    assert_eq!(f[0].message, "frame column Z has no layout sensor");
    let empty = frames_of(vec![0, 10], &[], Vec::new());
    let f = checks::check_frames(&empty, &lay_a(), 100.0);
    assert_eq!(ids(&f), vec!["LOG005"]);
    assert_eq!(f[0].message, "layout sensor A has no frame column");
}

// ---- step rules ----

#[test]
fn ok_step_is_numbered_and_has_no_finding() {
    let (fr, lay) = one_side(&pulse(30, 300.0));
    let st = steps::detect(&fr, &lay, 100.0, 20.0);
    assert_eq!(st.len(), 1);
    assert_eq!(st[0].status, Status::Ok);
    assert_eq!(st[0].number, Some(1));
    assert!(checks::check_steps(&st).is_empty());
}

#[test]
fn contact_time_is_span_plus_one_frame() {
    let (fr, lay) = one_side(&pulse(30, 300.0));
    let st = steps::detect(&fr, &lay, 100.0, 20.0);
    assert_eq!(st[0].start_ms, 30);
    assert_eq!(st[0].end_ms, 320);
    assert!((st[0].ct_ms - 300.0).abs() < 1e-9);
}

#[test]
fn stp001_fires_on_step_at_file_edge() {
    let mut values = vec![300.0; 30];
    values.extend(vec![0.0; 3]);
    let (fr, lay) = one_side(&values);
    let st = steps::detect(&fr, &lay, 100.0, 20.0);
    assert_eq!(st[0].status, Status::Clipped);
    assert_eq!(st[0].number, None);
    let f = checks::check_steps(&st);
    assert_eq!(ids(&f), vec!["STP001"]);
    assert_eq!(f[0].severity, "info");
}

#[test]
fn stp002_fires_below_200_ms() {
    let (fr, lay) = one_side(&pulse(12, 300.0));
    let st = steps::detect(&fr, &lay, 100.0, 20.0);
    assert_eq!(st[0].status, Status::Short);
    let f = checks::check_steps(&st);
    assert_eq!(ids(&f), vec!["STP002"]);
    assert_eq!(f[0].message, "side L, 30-140 ms: contact time 120.0 ms is below 200 ms, left out");
}

#[test]
fn stp003_fires_above_2000_ms() {
    let (fr, lay) = one_side(&pulse(250, 300.0));
    let st = steps::detect(&fr, &lay, 100.0, 20.0);
    assert_eq!(st[0].status, Status::Long);
    assert_eq!(ids(&checks::check_steps(&st)), vec!["STP003"]);
}

#[test]
fn force_below_threshold_gives_no_step() {
    // 100 kPa on 100 mm2 is 10 N, below the 20 N threshold.
    let (fr, lay) = one_side(&pulse(30, 100.0));
    assert!(steps::detect(&fr, &lay, 100.0, 20.0).is_empty());
}

#[test]
fn side_force_is_pressure_times_area_in_newton() {
    let (fr, lay) = one_side(&[300.0, 0.0]);
    let force = steps::side_force(&fr, &lay);
    assert!((force[0] - 30.0).abs() < 1e-12);
    assert_eq!(force[1], 0.0);
}

#[test]
fn stp004_fires_on_unequal_counts_only() {
    let f = checks::stp004(4, 3);
    assert_eq!(ids(&f), vec!["STP004"]);
    assert_eq!(f[0].message, "1 extra L step(s) dropped (L 4, R 3)");
    assert_eq!(checks::stp004(2, 3)[0].message, "1 extra R step(s) dropped (L 2, R 3)");
    assert!(checks::stp004(3, 3).is_empty());
}

// ---- metrics ----

#[test]
fn pti_uses_the_rectangle_rule() {
    let (fr, lay) = one_side(&pulse(30, 300.0));
    let g = metrics::group_stats(&fr, &lay, 3, 32, 0.01);
    assert!((g.pp - 300.0).abs() < 1e-12);
    assert!((g.pti - 90.0).abs() < 1e-9);
    assert!((g.area_mm2 - 100.0).abs() < 1e-12);
    assert!((g.pti_fa.unwrap() - 90.0).abs() < 1e-9);
}

#[test]
fn contact_area_needs_10_kpa_and_pti_fa_is_none_without_contact() {
    let (fr, lay) = one_side(&[0.0, 9.9, 9.9, 0.0]);
    let g = metrics::group_stats(&fr, &lay, 1, 2, 0.01);
    assert_eq!(g.area_mm2, 0.0);
    assert_eq!(g.pti_fa, None);
    let (fr, lay) = one_side(&[0.0, 10.0, 10.0, 0.0]);
    let g = metrics::group_stats(&fr, &lay, 1, 2, 0.01);
    assert_eq!(g.area_mm2, 100.0);
}

#[test]
fn region_rows_follow_the_fixed_region_order() {
    let values = pulse(30, 300.0);
    let fr = frames_of(
        (0..values.len()).map(|i| i as i64 * 10).collect(),
        &["T", "H"],
        vec![values.clone(), values.clone()],
    );
    let lay = vec![
        Sensor::new("T", "L", "toes2_5", 0.0, 0.0, 100.0),
        Sensor::new("H", "L", "heel", 0.0, 0.0, 100.0),
    ];
    let st = steps::detect(&fr, &lay, 100.0, 20.0);
    let rows = metrics::compute(&fr, &lay, &st, 100.0, By::Region);
    let groups: Vec<String> = rows.iter().map(|r| r.group.clone()).collect();
    assert_eq!(groups, vec!["heel", "toes2_5"]);
    let all = metrics::compute(&fr, &lay, &st, 100.0, By::Step);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].group, "all");
}

// ---- symmetry ----

#[test]
fn si_formula_and_undefined_cases() {
    let v = symmetry::si(Some(100.0), Some(120.0)).unwrap();
    assert!((v - 20.0 / 110.0 * 100.0).abs() < 1e-9);
    assert_eq!(symmetry::si(Some(0.0), Some(0.0)), None);
    assert_eq!(symmetry::si(None, Some(1.0)), None);
}

#[test]
fn asy001_fires_beyond_the_limit_only() {
    let rows = vec![row("L", 1, "heel", 100.0), row("R", 1, "heel", 120.0)];
    let (si_rows, f) = symmetry::compute(&rows, Metric::Pp, 10.0);
    assert_eq!(ids(&f), vec!["ASY001"]);
    assert_eq!(f[0].message, "region heel: mean SI +18.2% is beyond the limit of 10.0%");
    assert_eq!(si_rows.last().unwrap().flag, "ASY001");
    let (si_rows, f) = symmetry::compute(&rows, Metric::Pp, 20.0);
    assert!(f.is_empty());
    assert_eq!(si_rows.last().unwrap().flag, "");
}

#[test]
fn symmetry_pairs_by_order_and_reports_stp004() {
    let rows = vec![
        row("L", 1, "heel", 100.0),
        row("L", 2, "heel", 100.0),
        row("R", 1, "heel", 100.0),
    ];
    let (si_rows, f) = symmetry::compute(&rows, Metric::Pp, 10.0);
    assert_eq!(ids(&f), vec!["STP004"]);
    assert_eq!(si_rows.len(), 2); // one pair and the mean
    assert_eq!(si_rows[0].pair, Some(1));
    assert_eq!(si_rows[1].kind(), "mean");
}

// ---- input and number format ----

#[test]
fn has_error_ignores_warnings_and_info() {
    let warn = checks::stp004(1, 2);
    assert!(!checks::has_error(&warn));
    let err = checks::check_layout(&[Sensor::new("A", "L", "heel", 0.0, 0.0, -1.0)]);
    assert!(checks::has_error(&err));
}

#[test]
fn csv_parser_handles_quotes_crlf_and_blank_lines() {
    let recs = io::parse_csv("a,\"b,c\",\"d\"\"e\"\r\n\r\nx,y\n");
    assert_eq!(recs.len(), 3);
    assert_eq!(recs[0].fields, vec!["a", "b,c", "d\"e"]);
    assert!(recs[1].fields.is_empty());
    assert_eq!(recs[2].fields, vec!["x", "y"]);
    assert_eq!(recs[2].line, 3);
}

#[test]
fn python_number_text() {
    assert_eq!(format::py_repr(350.0), "350.0");
    assert_eq!(format::py_repr(76.32454800000001), "76.32454800000001");
    assert_eq!(format::py_repr(-5.0), "-5.0");
    assert_eq!(format::py_repr(0.00001), "1e-05");
    assert_eq!(format::py_repr(1e16), "1e+16");
    assert_eq!(format::py_g(10.0), "10");
    assert_eq!(format::py_g(1200.0), "1200");
    assert_eq!(format::py_g(1000.0 / 30.0), "33.3333");
    assert_eq!(format::signed_pct(Some(-0.0)), "+0.0%");
    assert_eq!(format::signed_pct(Some(-26.08)), "-26.1%");
    assert_eq!(format::py_str_repr("X"), "'X'");
    assert_eq!(format::py_str_repr("it's"), "\"it's\"");
}

#[test]
fn json_text_matches_python_indent_2() {
    let v = Json::List(vec![Json::Obj(vec![
        ("a".to_string(), Json::Int(1)),
        ("b".to_string(), Json::Num(2.0)),
        ("c".to_string(), Json::Null),
        ("d".to_string(), Json::str("\u{e9}\"")),
    ])]);
    assert_eq!(
        v.pretty(),
        "[\n  {\n    \"a\": 1,\n    \"b\": 2.0,\n    \"c\": null,\n    \"d\": \"\\u00e9\\\"\"\n  }\n]"
    );
    assert_eq!(Json::List(Vec::new()).pretty(), "[]");
}
