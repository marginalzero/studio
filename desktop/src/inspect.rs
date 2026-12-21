use crate::{Studio, Value, catalog::identifier, display_name};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Node {
    pub tag: i8,
    pub attribute: u8,
    pub count: usize,
    pub bytes: String,
    pub children: Vec<Node>,
}
impl From<&Value> for Node {
    fn from(v: &Value) -> Self {
        Self {
            tag: v.tag(),
            attribute: v.attribute(),
            count: v.count(),
            bytes: display_name(v.bytes()),
            children: v.children().iter().map(Node::from).collect(),
        }
    }
}
#[derive(Serialize)]
pub struct Descriptor {
    pub kind: &'static str,
    pub count: Option<String>,
    pub data: Vec<Node>,
    pub limitation: &'static str,
}
impl Studio {
    pub fn inspect(&self, id: &str, name: &str, offset: Option<u64>) -> Result<Descriptor, String> {
        identifier(name, false)?;
        let views = self.browse(id, "views[]")?;
        let mut d = Descriptor {
            kind: "View",
            count: None,
            data: vec![],
            limitation: "Definition and dependencies unavailable. No evaluation requested.",
        };
        if views
            .symbols()
            .ok_or("View metadata unavailable")?
            .any(|s| s == name.as_bytes())
        {
            return Ok(d);
        }
        let ty = self.browse(id, &format!("type {name}"))?;
        if ty.tag() != -5 {
            return Err("Unsupported type metadata".into());
        }
        let t = i16::from_le_bytes(ty.bytes().try_into().map_err(|_| "Invalid type")?);
        d.kind = match t {
            0 => "List",
            1..=19 => "Vector",
            99 => "Dictionary",
            98 => "Table",
            100..=112 => "Function",
            _ => "Atom",
        };
        if !matches!(t, 0..=19 | 99) {
            d.limitation = "Source or storage metadata unavailable";
            return Ok(d);
        }
        d.limitation = "Live · Up to 25 items per read";
        let n = self
            .browse(id, &format!("count {name}"))?
            .as_long()
            .ok_or("Count unavailable")?;
        d.count = Some(n.to_string());
        if let Some(start) = offset {
            if start >= n.max(0) as u64 {
                return Err("Offset outside object".into());
            }
            let sides: &[&str] = if t == 99 { &["key ", "value "] } else { &[""] };
            for side in sides {
                let v = self.browse(id, &format!("{start} 25 sublist {side}{name}"))?;
                if v.count() > 25 {
                    return Err("Peer exceeded child limit".into());
                }
                d.data.push(Node::from(&v))
            }
        }
        Ok(d)
    }
}
