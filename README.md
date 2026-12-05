# plantar-pressure-viewer-rs

[![ci](https://github.com/andrew-myers-collab/plantar-pressure-viewer-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/andrew-myers-collab/plantar-pressure-viewer-rs/actions/workflows/ci.yml)

> **Not a medical device.** This is a signal-processing demonstration. It gives no diagnosis, no risk score, and no clinical thresholds. It makes no health claims (see the FDA general wellness guidance in the references).

A Rust port of the Python tool `plantar-pressure-viewer`. In-shoe pressure insoles write long frame logs that are hard to read without vendor software, and the common step metrics (peak pressure, pressure-time integral) are computed in different ways by different tools. This tool reads a synthetic frame log and a sensor layout, finds each step, and computes peak pressure, two stated pressure-time integrals, contact area, and a left/right symmetry index per step and foot region. It keeps the rules, rule IDs, rounding, and exit codes of the original, so that a reader can compare the two implementations. Rust standard library only, no crates.

## Quick start

```
cargo test
cargo run --quiet -- demo
cargo run --quiet -- metrics --frames samples/walk_asym.csv --layout samples/layout.csv
cargo run --quiet -- check --frames samples/defects/frames.csv --layout samples/defects/layout.csv
```

Commands (all take `--frames`, `--layout`, `--rate` (default 100 Hz), `--force-threshold` (default 20.0 N), `--format text|csv|json`, `--out FILE`):

- `steps`: one row per detected step with status `ok`, `clipped`, `short`, or `long`.
- `metrics [--by step|region|sensor]`: PP, PTI, PTI_fa, contact area per complete step. Text output ends with the mean SI block.
- `symmetry [--metric pp|pti|pti_fa] [--si-limit PCT]`: SI per region and step pair, mean SI, ASY001 flags.
- `check`: findings only.
- `demo`: runs `metrics` on `samples/walk_asym.csv` and `samples/layout.csv` (the demo of the original).

Exit codes: 0 no error, 1 any finding of severity error, 2 usage or file error. When a file has error findings, the other commands print the findings to stderr and exit 1 without computing.

## Input formats

Layout CSV: `sensor,side,region,x_mm,y_mm,area_mm2`. `side` is `L` or `R`. `region` is one of `heel`, `midfoot`, `met1`, `met2_3`, `met4_5`, `hallux`, `toes2_5`.

Frames CSV: `t_ms,<sensor>,<sensor>,...`. One column per layout sensor, values in kPa, one row per sample.

## Formulas

| Name | Formula | Unit |
|---|---|---|
| Sensor force F_i | p_i x a_i x 0.001 | N (kPa x mm2 = mN) |
| Contact time CT | (last t_ms - first t_ms) + 1000 / rate | ms |
| Peak pressure PP_i | max over step frames of p_i(k) | kPa |
| Region PP | max of PP_i over the region sensors | kPa |
| PTI_i | sum over step frames of p_i(k) x dt, dt = 1 / rate | kPa*s |
| Region PTI | max of PTI_i over the region sensors | kPa*s |
| Contact area A_r | sum of a_i where PP_i >= 10.0 kPa | mm2 (printed as cm2) |
| FTI_r | sum_k (sum_i p_i(k) x a_i) x dt | kPa*mm2*s |
| PTI_fa | FTI_r / A_r (n/a when A_r = 0) | kPa*s |
| SI | (X_R - X_L) / (0.5 x (X_R + X_L)) x 100 | % |

A step is a maximal run of frames where the total force of one foot is at least the threshold. A step that touches the first or last frame is `clipped`. CT below 200 ms is `short`. CT above 2000 ms is `long`. These three are left out of all metrics. Steps are numbered per side, counting complete steps only. Left step k pairs with right step k.

## Checks

| ID | Severity | Meaning |
|---|---|---|
| LAY001 | error | duplicate sensor ID |
| LAY002 | error | area_mm2 <= 0 |
| LAY003 | error | unknown side or region |
| LOG001 | error | t_ms not strictly increasing |
| LOG002 | error | sample interval differs from 1000 / rate by more than 10% |
| LOG003 | error | negative pressure |
| LOG004 | warning | pressure above 1200.0 kPa (value kept) |
| LOG005 | error | frame column with no layout sensor, or layout sensor with no column |
| STP001 | info | clipped step, left out |
| STP002 | warning | contact time below 200 ms, left out |
| STP003 | warning | contact time above 2000 ms, left out |
| STP004 | warning | unequal complete-step counts, extra steps dropped |
| ASY001 | warning | mean SI beyond `--si-limit` for a region |

The default SI limit of 10.0% has no clinical meaning. It is a plain display limit.

## Sample output

`cargo run --quiet -- demo` prints 56 rows (4 steps x 2 feet x 7 regions) and the mean SI block. This is the output of the original on the same data (`golden/asym_metrics_text/stdout.txt`); the golden test checks that the port prints the same text. First rows and the end:

```
L  step 1  region heel      PP  350.0 kPa  PTI  65.7 kPa*s  PTI_fa  62.9 kPa*s  area  2.00 cm2
L  step 1  region midfoot   PP  150.0 kPa  PTI  28.6 kPa*s  PTI_fa  25.8 kPa*s  area  2.00 cm2
L  step 1  region met1      PP  520.0 kPa  PTI  99.2 kPa*s  PTI_fa  99.2 kPa*s  area  1.00 cm2
...
Mean SI, metric pp
heel  mean SI +0.0%
midfoot  mean SI +0.0%
met1  mean SI -26.1%  ASY001
met2_3  mean SI +0.0%
met4_5  mean SI +0.0%
hallux  mean SI +0.0%
toes2_5  mean SI +0.0%
```

## Design notes

- Modules: `io` (CSV in), `model` (sensors, frames), `steps`, `metrics`, `symmetry`, `checks` (rule IDs), `report` (text, CSV, JSON), `format` (number and JSON text), `cli`. `cli::run` returns stdout, stderr, and the exit code as values, so tests run the whole program in process.
- No crates. A small CSV reader (with quoted fields) and a JSON writer are written by hand.
- Numbers in JSON use the shortest text that reads back to the same float, in the same form as the original (`350.0`, `1e-05`). Sums run left to right from zero, as in the original, so the float results are the same.
- Rectangle rule: PTI sums p x dt over the step frames (76.32 kPa*s for R step 1, met1, not 76.39 from the continuous integral).
- No interpolation between sensors and no smoothing. The 10 kPa contact rule is the original's own choice.
- Golden files: 18 cases made by running the original; see `golden/README.md`.

## Differences from the original

- The `heatmap` command (SVG heat map) is not ported. The port exits 2 with a message for this command. The color stops, the SVG writer, and `demo/heatmap_pp.svg` are left out.
- `tools/gen_samples.py` (sample generator) is not ported. The samples are copied from the original.
- The port adds the `demo` command; the original runs `metrics` on the sample walk as its demo.
- `--rate 0`: the original stops with a Python traceback (division by zero, exit 1). The port prints an error and exits 2.
- Usage and file error text differs (the original uses Python argparse and OS messages). The exit code (2) is the same. Option names cannot be shortened (argparse accepts unique prefixes such as `--form`).
- Number parsing uses Rust rules: `1_000` (accepted by Python) is a bad number in the port.
- A frame file with a repeated column name: the port uses the first column with that name.
- All rule IDs (LAY001 to ASY001) are ported. No rule is left out.

## Limits

- One sampling rate per file.
- No calibration: input must already be in kPa.
- No center-of-pressure path and no gait events other than foot contact and foot off.
- Pairing is by step order, not by time.
- No live capture and no vendor file formats.
- The code was written on a computer without a Rust compiler; GitHub Actions builds and tests it.

## References

- Melai T. et al., "Calculation of plantar pressure time integral, an alternative approach", Gait & Posture 34(3):379-383, 2011, doi:10.1016/j.gaitpost.2011.06.005.
- Robinson R.O., Herzog W., Nigg B.M., "Use of force platform variables to quantify the effects of chiropractic manipulation on gait symmetry", J Manipulative Physiol Ther 10:172-176, 1987.
- Cavanagh P.R., Ulbrecht J.S., "Clinical plantar pressure measurement in diabetes: rationale and methodology", The Foot 4:123-135, 1994. Background on PP and regional masks; the region names here are generic.
- W3C, Scalable Vector Graphics (SVG) 1.1 (Second Edition). Cited by the original for its heat map, which this port leaves out.
- U.S. FDA, "General Wellness: Policy for Low Risk Devices", final guidance, January 2026 (docket FDA-2014-N-1039). Cited only to explain why the tool makes no health claims. The tool claims no regulatory status.

All data is synthetic.

## License

MIT. See `LICENSE`.
