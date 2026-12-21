use crate::{Studio, Value, message};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Object {
    pub name: String,
    pub keyed: Option<bool>,
    pub reason: Option<String>,
}
#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    pub kind: String,
    pub key: bool,
    pub attr: String,
    pub meaning: String,
}
pub fn attribute(s: &str) -> &'static str {
    match s {
        "s" => "Sorted",
        "u" => "Unique",
        "p" => "Parted",
        "g" => "Grouped",
        "" => "None",
        _ => "Unknown",
    }
}

pub fn display_name(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|&b| std::ascii::escape_default(b).map(char::from))
        .collect()
}
pub(crate) fn identifier(name: &str, qualified: bool) -> Result<(), String> {
    let valid = |part: &str| {
        part.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && !matches!(
                part,
                "select"
                    | "from"
                    | "delete"
                    | "update"
                    | "exec"
                    | "by"
                    | "where"
                    | "exit"
                    | "system"
                    | "value"
                    | "get"
                    | "set"
            )
    };
    if name.len() <= 255
        && (valid(name)
            || (qualified
                && name.starts_with('.')
                && name[1..].contains('.')
                && name[1..].split('.').all(valid)))
    {
        Ok(())
    } else {
        Err("Unsupported q identifier. No request sent.".into())
    }
}
fn names(v: &Value) -> Result<Vec<String>, String> {
    Ok(v.symbols()
        .ok_or("Expected symbols")?
        .map(display_name)
        .collect())
}
impl Studio {
    pub(crate) fn browse(&self, id: &str, q: &str) -> Result<Value, String> {
        let connection = self.connection(id)?;
        if connection.execution {
            return Err("Use a browse session".into());
        }
        connection
            .owner
            .submit(q.as_bytes(), self.timeout)
            .and_then(|job| job.wait())
            .map_err(message)
    }
    pub fn catalog(&self, id: &str) -> Result<Vec<Object>, String> {
        let root = self.browse(id, "tables[]")?;
        let mut objects = vec![];
        for name in names(&root)?.into_iter().take(100) {
            let result = identifier(&name, false)
                .and_then(|_| self.browse(id, &format!("keys {name}")))
                .and_then(|v| names(&v));
            objects.push(Object {
                name,
                keyed: result.as_ref().ok().map(|keys| !keys.is_empty()),
                reason: result.err(),
            });
        }
        Ok(objects)
    }
    pub fn describe(&self, id: &str, name: &str) -> Result<Vec<Column>, String> {
        identifier(name, true)?;
        let meta = self.browse(id, &format!("meta {name}"))?;
        let [left, right] = meta.children() else {
            return Err("Unsupported metadata".into());
        };
        let field = |v: &Value, key: &[u8]| {
            v.columns()?
                .find(|(k, _)| *k == key)
                .map(|(_, column)| column.clone())
        };
        let cols = names(&field(left, b"c").ok_or("Missing names")?)?;
        let types = field(right, b"t").ok_or("Missing types")?;
        let attrs = names(&field(right, b"a").ok_or("Missing attributes")?)?;
        if types.tag() != 10 || cols.len() != types.count() || cols.len() != attrs.len() {
            return Err("Inconsistent metadata".into());
        }
        let keys = names(&self.browse(id, &format!("keys {name}"))?)?;
        Ok(cols
            .into_iter()
            .zip(types.bytes())
            .zip(attrs)
            .map(|((name, t), attr)| Column {
                key: keys.contains(&name),
                name,
                kind: char::from(*t).to_string(),
                meaning: attribute(&attr).into(),
                attr,
            })
            .collect())
    }
}
