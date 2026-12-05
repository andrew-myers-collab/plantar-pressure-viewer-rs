//! Golden tests: the port output must equal the output of the original tool on the same input.
//! Numbers may differ by 1e-9 (relative) at most; all other text must be equal.

use std::fs;
use std::path::{Path, PathBuf};

use plantar_pressure_viewer::cli;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> String {
    match fs::read_to_string(path) {
        Ok(text) => text.replace("\r\n", "\n"),
        Err(e) => panic!("{}: {}", path.display(), e),
    }
}

fn is_number_char(c: char) -> bool {
    c.is_ascii_digit() || c == '.' || c == '-' || c == '+' || c == 'e'
}

fn token_end(chars: &[char], start: usize) -> usize {
    let mut end = start;
    while end < chars.len() && is_number_char(chars[end]) {
        end += 1;
    }
    end
}

fn around(chars: &[char], at: usize) -> String {
    let start = at.saturating_sub(40);
    let end = (at + 40).min(chars.len());
    chars[start..end].iter().collect()
}

/// Compare the port output with the golden text.
fn same_output(got: &str, want: &str) -> Result<(), String> {
    let a: Vec<char> = got.replace("\r\n", "\n").chars().collect();
    let b: Vec<char> = want.replace("\r\n", "\n").chars().collect();
    let mut i = 0usize;
    let mut j = 0usize;
    while i < a.len() && j < b.len() {
        let num_a = a[i].is_ascii_digit() || a[i] == '-';
        let num_b = b[j].is_ascii_digit() || b[j] == '-';
        if num_a && num_b {
            let ea = token_end(&a, i);
            let eb = token_end(&b, j);
            let ta: String = a[i..ea].iter().collect();
            let tb: String = b[j..eb].iter().collect();
            if ta != tb {
                let close = match (ta.parse::<f64>(), tb.parse::<f64>()) {
                    (Ok(x), Ok(y)) => (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0),
                    _ => false,
                };
                if !close {
                    return Err(format!(
                        "got {} where golden has {}\n  port:   ...{}...\n  golden: ...{}...",
                        ta,
                        tb,
                        around(&a, i),
                        around(&b, j)
                    ));
                }
            }
            i = ea;
            j = eb;
        } else if a[i] == b[j] {
            i += 1;
            j += 1;
        } else {
            return Err(format!(
                "text differs\n  port:   ...{}...\n  golden: ...{}...",
                around(&a, i),
                around(&b, j)
            ));
        }
    }
    if i == a.len() && j == b.len() {
        Ok(())
    } else {
        Err(format!("length differs: port {} chars, golden {} chars", a.len(), b.len()))
    }
}

fn case_args(case: &str) -> Vec<String> {
    let text = read(&root().join("golden").join(case).join("args.txt"));
    text.split_whitespace()
        .map(|a| {
            if a.starts_with("golden/") {
                root().join(a).to_string_lossy().into_owned()
            } else {
                a.to_string()
            }
        })
        .collect()
}

fn check_case(case: &str) {
    let dir = root().join("golden").join(case);
    let outcome = cli::run(&case_args(case));
    let want_code: i32 = read(&dir.join("exit.txt")).trim().parse().expect("exit.txt holds a number");
    assert_eq!(outcome.code, want_code, "{}: exit code", case);
    if let Err(e) = same_output(&outcome.stdout, &read(&dir.join("stdout.txt"))) {
        panic!("{}: stdout: {}", case, e);
    }
    if let Err(e) = same_output(&outcome.stderr, &read(&dir.join("stderr.txt"))) {
        panic!("{}: stderr: {}", case, e);
    }
}

#[test]
fn golden_has_three_or_more_cases() {
    let mut cases = 0;
    for entry in fs::read_dir(root().join("golden")).expect("golden folder") {
        let path = entry.expect("dir entry").path();
        if path.join("args.txt").exists() {
            cases += 1;
        }
    }
    assert!(cases >= 3, "only {} golden cases", cases);
}

#[test]
fn compare_allows_float_noise_only() {
    assert!(same_output("x 76.32454800000001\n", "x 76.324548\n").is_ok());
    assert!(same_output("x 76.4\n", "x 76.3\n").is_err());
    assert!(same_output("a\n", "b\n").is_err());
    assert!(same_output("a\r\nb\n", "a\nb\n").is_ok());
}

#[test]
fn golden_even_metrics_json() {
    check_case("even_metrics_json");
}

#[test]
fn golden_even_check_text() {
    check_case("even_check_text");
}

#[test]
fn golden_even_symmetry_csv() {
    check_case("even_symmetry_csv");
}

#[test]
fn golden_asym_metrics_text() {
    check_case("asym_metrics_text");
}

#[test]
fn golden_asym_metrics_step_json() {
    check_case("asym_metrics_step_json");
}

#[test]
fn golden_asym_metrics_sensor_csv() {
    check_case("asym_metrics_sensor_csv");
}

#[test]
fn golden_asym_steps_json() {
    check_case("asym_steps_json");
}

#[test]
fn golden_asym_symmetry_json() {
    check_case("asym_symmetry_json");
}

#[test]
fn golden_asym_symmetry_pti_fa_text() {
    check_case("asym_symmetry_pti_fa_text");
}

#[test]
fn golden_asym_symmetry_pti_text() {
    check_case("asym_symmetry_pti_text");
}

#[test]
fn golden_defects_check_json() {
    check_case("defects_check_json");
}

#[test]
fn golden_defects_check_text() {
    check_case("defects_check_text");
}

#[test]
fn golden_defects_check_csv() {
    check_case("defects_check_csv");
}

#[test]
fn golden_defects_metrics_text() {
    check_case("defects_metrics_text");
}

#[test]
fn golden_edge_steps_json() {
    check_case("edge_steps_json");
}

#[test]
fn golden_edge_steps_text() {
    check_case("edge_steps_text");
}

#[test]
fn golden_edge_symmetry_text() {
    check_case("edge_symmetry_text");
}

#[test]
fn golden_edge_metrics_csv() {
    check_case("edge_metrics_csv");
}

#[test]
fn demo_prints_the_original_demo_output() {
    let outcome = cli::demo();
    assert_eq!(outcome.code, 0);
    let want = read(&root().join("golden").join("asym_metrics_text").join("stdout.txt"));
    if let Err(e) = same_output(&outcome.stdout, &want) {
        panic!("demo: {}", e);
    }
}
