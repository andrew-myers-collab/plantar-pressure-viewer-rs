//! Number, JSON, and CSV text in the same form as the original tool prints.

/// Shortest round-trip text of a float, like Python `repr(float)`.
pub fn py_repr(v: f64) -> String {
    if v.is_nan() {
        return "nan".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf".to_string() } else { "-inf".to_string() };
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0.0".to_string() } else { "0.0".to_string() };
    }
    let a = v.abs();
    if a >= 1e16 || a < 1e-4 {
        // Rust gives "1.5e-5"; Python gives "1.5e-05".
        let s = format!("{:e}", v);
        return python_exponent(&s);
    }
    let s = format!("{}", v);
    if s.contains('.') {
        s
    } else {
        s + ".0"
    }
}

/// Float text like Python `format(v, "g")`: 6 significant digits, no trailing zeros.
pub fn py_g(v: f64) -> String {
    if v.is_nan() {
        return "nan".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf".to_string() } else { "-inf".to_string() };
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0".to_string() } else { "0".to_string() };
    }
    let s = format!("{:.5e}", v);
    let (mant, exp) = match s.split_once('e') {
        Some(parts) => parts,
        None => return s.clone(),
    };
    let e: i32 = exp.parse().unwrap_or(0);
    if e < -4 || e >= 6 {
        let m = strip_zeros(mant);
        let sign = if e < 0 { '-' } else { '+' };
        format!("{}e{}{:02}", m, sign, e.abs())
    } else {
        let decimals = (5 - e) as usize;
        strip_zeros(&format!("{:.*}", decimals, v))
    }
}

fn strip_zeros(s: &str) -> String {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s.to_string()
    }
}

// Turn Rust "1.5e-5" into Python "1.5e-05".
fn python_exponent(s: &str) -> String {
    match s.split_once('e') {
        Some((mant, exp)) => {
            let e: i32 = exp.parse().unwrap_or(0);
            let sign = if e < 0 { '-' } else { '+' };
            format!("{}e{}{:02}", mant, sign, e.abs())
        }
        None => s.to_string(),
    }
}

/// Fixed decimals, like Python `f"{v:.Nf}"`.
pub fn fixed(v: f64, decimals: usize) -> String {
    if v.is_nan() {
        return "nan".to_string();
    }
    format!("{:.*}", decimals, v)
}

/// Fixed decimals, or "n/a" for no value.
pub fn opt_fixed(v: Option<f64>, decimals: usize) -> String {
    match v {
        Some(x) => fixed(x, decimals),
        None => "n/a".to_string(),
    }
}

/// Signed percent with one decimal ("+0.0%"), or "n/a". Negative zero prints as "+0.0%".
pub fn signed_pct(v: Option<f64>) -> String {
    match v {
        None => "n/a".to_string(),
        Some(x) if x.is_nan() => "+nan%".to_string(),
        Some(x) => format!("{:+.1}%", x + 0.0),
    }
}

/// Python `repr(str)`: single quotes unless the text has a single quote and no double quote.
pub fn py_str_repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    out.push(quote);
    for c in s.chars() {
        let code = c as u32;
        if c == quote || c == '\\' {
            out.push('\\');
            out.push(c);
        } else if c == '\n' {
            out.push_str("\\n");
        } else if c == '\r' {
            out.push_str("\\r");
        } else if c == '\t' {
            out.push_str("\\t");
        } else if code < 0x20 || code == 0x7f {
            out.push_str(&format!("\\x{:02x}", code));
        } else {
            out.push(c);
        }
    }
    out.push(quote);
    out
}

/// A JSON value. Objects keep the key order.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Int(i64),
    Num(f64),
    Str(String),
    List(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn str(s: &str) -> Json {
        Json::Str(s.to_string())
    }

    pub fn opt_num(v: Option<f64>) -> Json {
        match v {
            Some(x) => Json::Num(x),
            None => Json::Null,
        }
    }

    /// Text with an indent of 2, like Python `json.dumps(value, indent=2)`.
    pub fn pretty(&self) -> String {
        let mut out = String::new();
        write_json(self, 0, &mut out);
        out
    }
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn write_json(value: &Json, depth: usize, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Int(n) => out.push_str(&n.to_string()),
        Json::Num(x) => out.push_str(&json_float(*x)),
        Json::Str(s) => out.push_str(&json_str(s)),
        Json::List(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (k, item) in items.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                out.push('\n');
                indent(out, depth + 1);
                write_json(item, depth + 1, out);
            }
            out.push('\n');
            indent(out, depth);
            out.push(']');
        }
        Json::Obj(fields) => {
            if fields.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (k, field) in fields.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                out.push('\n');
                indent(out, depth + 1);
                out.push_str(&json_str(&field.0));
                out.push_str(": ");
                write_json(&field.1, depth + 1, out);
            }
            out.push('\n');
            indent(out, depth);
            out.push('}');
        }
    }
}

/// A JSON number like Python's json module: repr text, NaN and Infinity as words.
pub fn json_float(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".to_string() } else { "-Infinity".to_string() };
    }
    py_repr(v)
}

/// A JSON string with ASCII-only text, like Python `json.dumps` (ensure_ascii).
pub fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        let code = c as u32;
        if c == '"' {
            out.push_str("\\\"");
        } else if c == '\\' {
            out.push_str("\\\\");
        } else if c == '\n' {
            out.push_str("\\n");
        } else if c == '\r' {
            out.push_str("\\r");
        } else if c == '\t' {
            out.push_str("\\t");
        } else if code == 0x08 {
            out.push_str("\\b");
        } else if code == 0x0c {
            out.push_str("\\f");
        } else if code < 0x20 || code > 0x7e {
            let mut buf = [0u16; 2];
            for unit in c.encode_utf16(&mut buf).iter() {
                out.push_str(&format!("\\u{:04x}", unit));
            }
        } else {
            out.push(c);
        }
    }
    out.push('"');
    out
}

fn csv_field(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// CSV text with a header row and LF line ends, no final line end.
pub fn csv_text(header: &[&str], rows: &[Vec<String>]) -> String {
    let mut lines: Vec<String> = Vec::new();
    let head: Vec<String> = header.iter().map(|h| csv_field(h)).collect();
    lines.push(head.join(","));
    for row in rows {
        let cells: Vec<String> = row.iter().map(|f| csv_field(f)).collect();
        lines.push(cells.join(","));
    }
    lines.join("\n")
}
