use crate::{Cell, Node, Series, Studio, Target, Value, display_name, grid::cells};
use serde::Serialize;

#[derive(Serialize)]
pub struct ResultView {
    pub received: usize,
    pub elapsed_ms: f64,
    pub engine_ms: Option<f64>,
    pub kind: &'static str,
    pub tag: i8,
    pub cells: Vec<Cell>,
    pub columns: Vec<Series>,
    pub detail: Option<Node>,
}
impl ResultView {
    fn new(value: &Value) -> Result<Self, String> {
        let tag = value.tag();
        let kind = match tag {
            98 => "Table",
            99 | 127 if value.children().iter().all(|v| v.tag() == 98) => "Keyed table",
            99 | 127 => "Dictionary",
            0 => "List",
            101 if value.bytes() == [0] => "Generic null",
            100..=112 => "Function",
            1..=19 => "Vector",
            _ => "Atom",
        };
        let mut view = Self {
            received: 0,
            elapsed_ms: 0.,
            engine_ms: None,
            kind,
            tag,
            cells: vec![],
            columns: vec![],
            detail: None,
        };
        if value.count() > 100_000 {
            return Err("Result too large. Request fewer rows or columns.".into());
        }
        match kind {
            "Table" | "Keyed table" => {
                let tables = if tag == 98 {
                    std::slice::from_ref(value)
                } else {
                    value.children()
                };
                for table in tables {
                    for (name, column) in table.columns().ok_or("Malformed table")? {
                        if (view.columns.len() + 1) * column.count() > 100_000 {
                            return Err("Result too large. Request fewer rows or columns.".into());
                        }
                        view.columns.push(Series {
                            name: display_name(name),
                            tag: column.tag(),
                            attribute: column.attribute(),
                            cells: cells(column, column.count())?,
                        })
                    }
                }
            }
            "Vector" | "Atom" => view.cells = cells(value, value.count())?,
            "Generic null" => {}
            _ => view.detail = Some(Node::from(value)),
        }
        Ok(view)
    }
}
impl Studio {
    pub fn open_editor(
        &self,
        parent: &str,
        confirmation: &str,
        auth: &str,
    ) -> Result<Target, String> {
        let browse = self.connection(parent)?;
        let p = &browse.profile;
        let required = if p.environment == "Production" {
            format!("{}:{}", p.host, p.port)
        } else {
            "execute".into()
        };
        if browse.execution || confirmation != required {
            return Err("Confirm the target to enable execution".into());
        }
        self.admit(p.clone(), auth, Some(parent.to_owned()))
    }
    pub fn evaluate(&self, id: &str, q: &str) -> Result<ResultView, String> {
        let start = std::time::Instant::now();
        let (value, bytes) = self.measured(id, q)?;
        let elapsed = start.elapsed().as_secs_f64() * 1000.;
        let mut view = ResultView::new(&value)?;
        view.elapsed_ms = elapsed;
        view.received = bytes;
        Ok(view)
    }
}
