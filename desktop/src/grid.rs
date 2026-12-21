use crate::{Studio, Value, catalog::identifier, display_name};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    pub name: String,
    pub columns: Vec<String>,
    pub offset: u64,
    pub limit: usize,
    #[serde(default)]
    pub filters: Vec<crate::Predicate>,
    #[serde(default)]
    pub sort: Option<crate::Sort>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cell {
    pub text: String,
    pub raw: String,
    pub state: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Series {
    pub name: String,
    pub tag: i8,
    pub attribute: u8,
    pub cells: Vec<Cell>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Page {
    pub columns: Vec<Series>,
    pub more: bool,
    pub query: String,
    pub rows: usize,
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}
fn number(tag: i8, n: i64, min: i64) -> (String, &'static str) {
    if n == min {
        return ("0N".into(), "null");
    }
    if n == min + 1 {
        return ("-0W".into(), "negativeInfinity");
    }
    if n == !min {
        return ("0W".into(), "positiveInfinity");
    }
    let text = match tag {
        12 => chrono::DateTime::from_timestamp(
            n.div_euclid(1_000_000_000) + 946684800,
            n.rem_euclid(1_000_000_000) as u32,
        )
        .map(|dt| dt.format("%Y.%m.%dD%H:%M:%S%.9f").to_string())
        .unwrap_or_else(|| n.to_string()),
        13 => format!("{}.{:02}m", 2000 + n.div_euclid(12), 1 + n.rem_euclid(12)),
        14 => chrono::DateTime::from_timestamp(n * 86400 + 946684800, 0)
            .map(|d| d.format("%Y.%m.%d").to_string())
            .unwrap_or_else(|| format!("{n} days")),
        16 => format!("{n} ns"),
        17 => format!("{n} min"),
        18 => format!("{n} s"),
        19 => format!("{n} ms"),
        _ => n.to_string(),
    };
    (text, "value")
}
fn float(f: f64) -> (String, &'static str) {
    if f.is_nan() {
        ("0n".into(), "nan")
    } else if f.is_infinite() {
        if f > 0.0 {
            ("0w".into(), "positiveInfinity")
        } else {
            ("-0w".into(), "negativeInfinity")
        }
    } else {
        (f.to_string(), "value")
    }
}
fn cell(tag: i8, b: &[u8]) -> Cell {
    let raw = hex(b);
    let (text, state) = match tag {
        1 => (format!("{}b", b[0]), "value"),
        2 if b.iter().all(|v| *v == 0) => ("0Ng".into(), "null"),
        2 => (
            format!(
                "{}-{}-{}-{}-{}",
                &raw[..8],
                &raw[8..12],
                &raw[12..16],
                &raw[16..20],
                &raw[20..]
            ),
            "value",
        ),
        4 => (format!("0x{raw}"), "value"),
        5 => number(
            tag,
            i16::from_le_bytes(b.try_into().unwrap()).into(),
            i16::MIN.into(),
        ),
        6 | 13 | 14 | 17..=19 => number(
            tag,
            i32::from_le_bytes(b.try_into().unwrap()).into(),
            i32::MIN.into(),
        ),
        7 | 12 | 16 => number(tag, i64::from_le_bytes(b.try_into().unwrap()), i64::MIN),
        8 => float(f32::from_le_bytes(b.try_into().unwrap()).into()),
        9 | 15 => float(f64::from_le_bytes(b.try_into().unwrap())),
        11 if b.is_empty() => ("`".into(), "null"),
        10 | 11 => (
            std::str::from_utf8(b)
                .map(str::to_owned)
                .unwrap_or_else(|_| display_name(b)),
            "value",
        ),
        _ => (format!("Nested · {} bytes", b.len()), "nested"),
    };
    Cell {
        text,
        raw,
        state: state.into(),
    }
}
pub(crate) fn cells(v: &Value, n: usize) -> Result<Vec<Cell>, String> {
    let tag = v.tag().abs();
    if n == 0 {
        return Ok(vec![]);
    }
    if tag == 0 {
        return Ok(v
            .children()
            .iter()
            .take(n)
            .map(|child| cell(0, &child.encode()))
            .collect());
    }
    if let Some(items) = v.symbols() {
        return Ok(items.take(n).map(|b| cell(11, b)).collect());
    }
    if !(1..=19).contains(&tag) || v.count() == 0 {
        return Err("Unsupported column".into());
    }
    Ok(v.bytes()
        .chunks_exact(v.bytes().len() / v.count())
        .take(n)
        .map(|b| cell(tag, b))
        .collect())
}
impl Preview {
    pub fn query(&self) -> Result<String, String> {
        identifier(&self.name, true)?;
        if !matches!(self.limit, 2 | 25 | 100 | 500 | 1000)
            || self.columns.is_empty()
            || self.columns.len() > 256
            || self.offset > i64::MAX as u64 - self.limit as u64
        {
            return Err("Choose a valid page and 1–256 columns".into());
        }
        for (i, col) in self.columns.iter().enumerate() {
            identifier(col, false)?;
            if self.columns[..i].contains(col) {
                return Err("Duplicate projection".into());
            }
        }
        if self.filters.len() > 32 {
            return Err("Too many filters".into());
        }
        let order = if let Some(sort) = &self.sort {
            if !self.columns.contains(&sort.column) {
                return Err("Include the sort column in the projection".into());
            }
            format!(
                ";{}{}",
                if sort.descending { ">" } else { "<" },
                sort.column
            )
        } else {
            String::new()
        };
        let conditions = self
            .filters
            .iter()
            .map(crate::Predicate::expression)
            .collect::<Result<Vec<_>, _>>()?;
        let clause = if conditions.is_empty() {
            String::new()
        } else {
            format!(" where {}", conditions.join(","))
        };
        Ok(format!(
            "select[{} {}{order}] {} from {}{clause}",
            self.offset,
            self.limit + 1,
            self.columns.join(","),
            self.name
        ))
    }
}
impl Studio {
    pub fn preview(&self, id: &str, spec: &Preview) -> Result<Page, String> {
        let query = spec.query()?;
        let v = self.browse(id, &query)?;
        let rows = v.count().min(spec.limit);
        let mut columns = vec![];
        let mut used = 0;
        for (name, column) in v.columns().ok_or("Expected table")? {
            if spec.columns.get(columns.len()).map(String::as_bytes) != Some(name) {
                return Err("Schema changed. Refresh columns.".into());
            }
            used += column.bytes().len() * 3 + rows * std::mem::size_of::<Cell>();
            if used > krustdb_client::LIMIT {
                return Err("Page too large. Request fewer columns.".into());
            }
            columns.push(Series {
                name: display_name(name),
                tag: column.tag(),
                attribute: column.attribute(),
                cells: cells(column, rows)?,
            });
        }
        if columns.len() != spec.columns.len() || v.count() > spec.limit + 1 {
            return Err("Unexpected page shape".into());
        }
        Ok(Page {
            columns,
            more: v.count() > rows,
            query,
            rows,
        })
    }
}
