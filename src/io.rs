//! Read layout and frame CSV files. Parsing is lenient so that the checks can report defects.

use crate::format::py_str_repr;
use crate::model::{Frames, Sensor};

pub const LAYOUT_HEADER: [&str; 6] = ["sensor", "side", "region", "x_mm", "y_mm", "area_mm2"];

/// One CSV record: the line number where it ends and its fields. A blank line gives no fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub line: usize,
    pub fields: Vec<String>,
}

/// Split CSV text into records. Supports quoted fields and CR, LF, or CRLF line ends.
pub fn parse_csv(text: &str) -> Vec<Record> {
    let chars: Vec<char> = text.chars().collect();
    let mut records = Vec::new();
    let mut fields: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut started = false;
    let mut line = 1usize;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if in_quotes {
            if c == '"' {
                if i + 1 < chars.len() && chars[i + 1] == '"' {
                    field.push('"');
                    i += 1;
                } else {
                    in_quotes = false;
                }
            } else {
                if c == '\n' {
                    line += 1;
                }
                field.push(c);
            }
        } else if c == '"' && field.is_empty() {
            in_quotes = true;
            started = true;
        } else if c == ',' {
            fields.push(field.clone());
            field.clear();
            started = true;
        } else if c == '\n' || c == '\r' {
            if c == '\r' && i + 1 < chars.len() && chars[i + 1] == '\n' {
                i += 1;
            }
            if started {
                fields.push(field.clone());
            }
            records.push(Record { line, fields: fields.clone() });
            fields.clear();
            field.clear();
            started = false;
            line += 1;
        } else {
            field.push(c);
            started = true;
        }
        i += 1;
    }
    if started {
        fields.push(field);
        records.push(Record { line, fields });
    }
    records
}

fn read_text(path: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path, e))?;
    // Drop a UTF-8 byte order mark.
    Ok(text.trim_start_matches('\u{feff}').to_string())
}

fn number(text: &str, path: &str, line: usize, what: &str) -> Result<f64, String> {
    text.trim()
        .parse::<f64>()
        .map_err(|_| format!("{}: line {}: bad number in {}: {}", path, line, what, py_str_repr(text)))
}

fn integer(text: &str, path: &str, line: usize, what: &str) -> Result<i64, String> {
    text.trim()
        .parse::<i64>()
        .map_err(|_| format!("{}: line {}: bad number in {}: {}", path, line, what, py_str_repr(text)))
}

/// Read a layout CSV: sensor,side,region,x_mm,y_mm,area_mm2.
pub fn read_layout(path: &str) -> Result<Vec<Sensor>, String> {
    let records = parse_csv(&read_text(path)?);
    let header_ok = match records.first() {
        Some(head) => {
            let names: Vec<&str> = head.fields.iter().map(|h| h.trim()).collect();
            names == LAYOUT_HEADER.to_vec()
        }
        None => false,
    };
    if !header_ok {
        return Err(format!("{}: layout header must be {}", path, LAYOUT_HEADER.join(",")));
    }
    let mut out = Vec::new();
    for rec in records.iter().skip(1) {
        if rec.fields.is_empty() {
            continue;
        }
        if rec.fields.len() != 6 {
            return Err(format!("{}: line {}: expected 6 fields", path, rec.line));
        }
        let f = &rec.fields;
        out.push(Sensor {
            sensor: f[0].trim().to_string(),
            side: f[1].trim().to_string(),
            region: f[2].trim().to_string(),
            x_mm: number(&f[3], path, rec.line, "x_mm")?,
            y_mm: number(&f[4], path, rec.line, "y_mm")?,
            area_mm2: number(&f[5], path, rec.line, "area_mm2")?,
        });
    }
    Ok(out)
}

/// Read a frame CSV: t_ms then one kPa column per sensor.
pub fn read_frames(path: &str) -> Result<Frames, String> {
    let records = parse_csv(&read_text(path)?);
    let header: Vec<String> = match records.first() {
        Some(head) if !head.fields.is_empty() && head.fields[0].trim() == "t_ms" => head.fields.clone(),
        _ => return Err(format!("{}: first column must be t_ms", path)),
    };
    let names: Vec<String> = header.iter().skip(1).map(|h| h.trim().to_string()).collect();
    let mut frames = Frames {
        times: Vec::new(),
        names: names.clone(),
        columns: vec![Vec::new(); names.len()],
    };
    for rec in records.iter().skip(1) {
        if rec.fields.is_empty() {
            continue;
        }
        if rec.fields.len() != header.len() {
            return Err(format!("{}: line {}: expected {} fields", path, rec.line, header.len()));
        }
        frames.times.push(integer(&rec.fields[0], path, rec.line, "t_ms")?);
        for k in 0..names.len() {
            let v = number(&rec.fields[k + 1], path, rec.line, &names[k])?;
            frames.columns[k].push(v);
        }
    }
    Ok(frames)
}
