# Golden files

Each folder is one case. The expected files were made by running the original Python tool
(`plantar-pressure-viewer`, Python 3.14) from the root of this repository:

```
python -m plantar_pressure_viewer <words of args.txt>
```

- `args.txt`: the command line (paths are relative to the repository root).
- `stdout.txt`, `stderr.txt`: what the original printed (LF line ends).
- `exit.txt`: the exit code of the original.

`tests/golden.rs` runs the port with the same arguments and compares all three. Numbers may
differ by 1e-9 (relative) at most; all other text must be equal.

Inputs are in `golden/inputs/`:

| File | Source |
|---|---|
| `layout.csv`, `walk_even.csv`, `walk_asym.csv` | copied from the original `samples/` |
| `defects_frames.csv`, `defects_layout.csv` | copied from the original `samples/defects/` |
| `edge_cut.csv` | the first 412 lines of `walk_even.csv` (cut at t = 4100 ms) |

Case groups:

- Clean: `even_*` (no findings, exit 0).
- Planted defects: `defects_*` (LAY001, LOG001 to LOG005, STP001, STP002, STP004; exit 1).
- Asymmetric walk: `asym_*` (ASY001 on met1; exit 0). `asym_metrics_text` is the demo of the original.
- Edge: `edge_*` (the last right step touches the file end: STP001, then STP004 for 4 left and 3 right steps).

All data is synthetic.
