//! Command line tests: exit codes for good input, findings, and usage or file errors.

use std::fs;
use std::path::PathBuf;

use plantar_pressure_viewer::cli::{self, Outcome};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn sample(name: &str) -> String {
    root().join("samples").join(name).to_string_lossy().into_owned()
}

fn defect(name: &str) -> String {
    root().join("samples").join("defects").join(name).to_string_lossy().into_owned()
}

/// Write text to a temp file and return its path.
fn temp_file(name: &str, text: &str) -> String {
    let path = std::env::temp_dir().join(format!("ppv-rs-{}-{}", std::process::id(), name));
    fs::write(&path, text).expect("write temp file");
    path.to_string_lossy().into_owned()
}

fn run(args: &[&str]) -> Outcome {
    let owned: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    cli::run(&owned)
}

#[test]
fn clean_check_exits_0_and_prints_nothing() {
    let out = run(&["check", "--frames", &sample("walk_even.csv"), "--layout", &sample("layout.csv")]);
    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, "");
}

#[test]
fn defect_files_exit_1_for_check_and_metrics() {
    let frames = defect("frames.csv");
    let layout = defect("layout.csv");
    let out = run(&["check", "--frames", &frames, "--layout", &layout]);
    assert_eq!(out.code, 1);
    for id in ["LAY001", "LOG001", "LOG002", "LOG003", "LOG004", "LOG005", "STP001", "STP002", "STP004"].iter() {
        assert!(out.stdout.contains(id), "missing {}", id);
    }
    let out = run(&["metrics", "--frames", &frames, "--layout", &layout]);
    assert_eq!(out.code, 1);
    assert_eq!(out.stdout, "");
    assert!(out.stderr.contains("Errors found. Fix the input files or run the check command."));
}

#[test]
fn missing_file_exits_2() {
    let out = run(&["steps", "--frames", "nope.csv", "--layout", &sample("layout.csv")]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.starts_with("error: "));
}

#[test]
fn empty_frames_file_exits_2() {
    let empty = temp_file("empty-frames.csv", "");
    let out = run(&["steps", "--frames", &empty, "--layout", &sample("layout.csv")]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("first column must be t_ms"));
}

#[test]
fn empty_layout_file_exits_2() {
    let empty = temp_file("empty-layout.csv", "");
    let out = run(&["steps", "--frames", &sample("walk_even.csv"), "--layout", &empty]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("layout header must be sensor,side,region,x_mm,y_mm,area_mm2"));
}

#[test]
fn bad_number_exits_2() {
    let frames = temp_file("bad-number.csv", "t_ms,A\n0,0.0\n10,abc\n");
    let layout = temp_file("bad-number-layout.csv", "sensor,side,region,x_mm,y_mm,area_mm2\nA,L,heel,0,0,100\n");
    let out = run(&["check", "--frames", &frames, "--layout", &layout]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("line 3: bad number in A: 'abc'"), "{}", out.stderr);
}

#[test]
fn wrong_field_count_exits_2() {
    let frames = temp_file("short-row.csv", "t_ms,A\n0,0.0\n10\n");
    let layout = temp_file("short-row-layout.csv", "sensor,side,region,x_mm,y_mm,area_mm2\nA,L,heel,0,0,100\n");
    let out = run(&["check", "--frames", &frames, "--layout", &layout]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("line 3: expected 2 fields"), "{}", out.stderr);
}

#[test]
fn wrong_option_exits_2() {
    let out = run(&["steps", "--frames", "a.csv", "--layout", "b.csv", "--bogus", "1"]);
    assert_eq!(out.code, 2);
    let out = run(&["symmetry", "--frames", "a.csv", "--layout", "b.csv", "--by", "step"]);
    assert_eq!(out.code, 2);
}

#[test]
fn bad_choice_and_bad_float_exit_2() {
    assert_eq!(run(&["steps", "--frames", "a", "--layout", "b", "--format", "xml"]).code, 2);
    assert_eq!(run(&["metrics", "--frames", "a", "--layout", "b", "--by", "toe"]).code, 2);
    assert_eq!(run(&["symmetry", "--frames", "a", "--layout", "b", "--metric", "ct"]).code, 2);
    assert_eq!(run(&["steps", "--frames", "a", "--layout", "b", "--rate", "fast"]).code, 2);
}

#[test]
fn missing_command_or_required_option_exits_2() {
    assert_eq!(run(&[]).code, 2);
    assert_eq!(run(&["steps"]).code, 2);
    assert_eq!(run(&["walk"]).code, 2);
    assert_eq!(run(&["steps", "--frames"]).code, 2);
}

#[test]
fn help_exits_0() {
    let out = run(&["--help"]);
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("Not a medical device."));
}

#[test]
fn heatmap_is_not_ported_and_exits_2() {
    let out = run(&["heatmap", "--frames", &sample("walk_even.csv"), "--layout", &sample("layout.csv")]);
    assert_eq!(out.code, 2);
}

#[test]
fn rate_zero_exits_2() {
    let out = run(&["steps", "--frames", &sample("walk_even.csv"), "--layout", &sample("layout.csv"), "--rate", "0"]);
    assert_eq!(out.code, 2);
}

#[test]
fn option_with_equals_sign_works() {
    let frames = format!("--frames={}", sample("walk_even.csv"));
    let layout = format!("--layout={}", sample("layout.csv"));
    let out = run(&["steps", &frames, &layout, "--format=csv"]);
    assert_eq!(out.code, 0);
    assert!(out.stdout.starts_with("side,step,start_ms,end_ms,ct_ms,peak_n,status\n"));
}

#[test]
fn out_option_writes_the_file_and_prints_nothing() {
    let target = std::env::temp_dir().join(format!("ppv-rs-{}-steps.txt", std::process::id()));
    let target_text = target.to_string_lossy().into_owned();
    let out = run(&[
        "steps",
        "--frames",
        &sample("walk_even.csv"),
        "--layout",
        &sample("layout.csv"),
        "--out",
        &target_text,
    ]);
    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, "");
    let written = fs::read_to_string(&target).expect("output file");
    assert!(written.starts_with("L  step 1  start 530 ms"));
    assert!(written.ends_with("ok\n"));
}

#[test]
fn symmetry_flags_asy001_on_the_asymmetric_walk() {
    let out = run(&["symmetry", "--frames", &sample("walk_asym.csv"), "--layout", &sample("layout.csv")]);
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("met1  mean SI -26.1%  ASY001"));
    let out = run(&["symmetry", "--frames", &sample("walk_even.csv"), "--layout", &sample("layout.csv")]);
    assert!(!out.stdout.contains("ASY001"));
}

#[test]
fn demo_exits_0_with_the_summary() {
    let out = run(&["demo"]);
    assert_eq!(out.code, 0);
    assert_eq!(out.stdout.lines().filter(|l| l.contains("region")).count(), 56);
    assert!(out.stdout.contains("Mean SI, metric pp"));
    assert!(out.stdout.contains("met1  mean SI -26.1%  ASY001"));
    assert!(out.stdout.contains("PP  400.0 kPa  PTI  76.3 kPa*s"));
}
