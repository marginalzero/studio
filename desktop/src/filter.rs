use crate::catalog::identifier;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Predicate {
    column: String,
    kind: String,
    op: String,
    value: String,
}

impl Predicate {
    pub(crate) fn expression(&self) -> Result<String, String> {
        identifier(&self.column, false)?;
        if !matches!(self.op.as_str(), "=" | "<>" | "<" | ">" | "<=" | ">=") {
            return Err("Unsupported predicate".into());
        }
        let v = &self.value;
        if v.len() > 4096 || v.chars().any(char::is_control) {
            return Err("Invalid literal".into());
        }
        let text = match self.kind.as_str() {
            "s" => format!(
                "`$({})",
                serde_json::to_string(v).map_err(|_| "Invalid symbol")?
            ),
            "j" => v.parse::<i64>().map_err(|_| "Expected a long")?.to_string(),
            "i" => format!("{}i", v.parse::<i32>().map_err(|_| "Expected an int")?),
            "h" => format!("{}h", v.parse::<i16>().map_err(|_| "Expected a short")?),
            "b" if matches!(v.as_str(), "0" | "1") => format!("{v}b"),
            "f" | "e" => {
                let n = v.parse::<f64>().map_err(|_| "Expected a number")?;
                if !n.is_finite() {
                    return Err("Choose a finite number".into());
                }
                format!("{n}{}", self.kind)
            }
            "p" => chrono::NaiveDateTime::parse_from_str(v, "%Y.%m.%dD%H:%M:%S%.f")
                .map_err(|_| "Expected a q timestamp")?
                .format("%Y.%m.%dD%H:%M:%S%.9f")
                .to_string(),
            _ => return Err("Unsupported filter type".into()),
        };
        Ok(format!("{}{}{text}", self.column, self.op))
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Sort {
    pub column: String,
    pub descending: bool,
}
