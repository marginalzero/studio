use crate::{Cell, Page};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, BufWriter, Write},
    path::Path,
};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, Deserialize, PartialEq)]
pub enum Format {
    Csv,
    Json,
}
#[derive(Deserialize)]
pub struct Export {
    pub page: Page,
    pub selected: Vec<usize>,
    pub keys: Vec<String>,
    pub format: Format,
    pub safe: bool,
    pub overwrite: bool,
}
fn schema(page: &Page) -> Vec<Value> {
    page.columns
        .iter()
        .map(|c| json!({"name":c.name,"tag":c.tag,"attribute":c.attribute}))
        .collect()
}
fn csv(out: &mut impl Write, values: impl Iterator<Item = String>, safe: bool) -> io::Result<()> {
    for (i, s) in values.enumerate() {
        if i > 0 {
            out.write_all(b",")?
        }
        let guard = if safe && s.trim_start().starts_with(['=', '+', '-', '@']) {
            "'"
        } else {
            ""
        };
        write!(out, "\"{guard}{}\"", s.replace('"', "\"\""))?;
    }
    out.write_all(b"\r\n")
}
fn file_error(_: io::Error) -> String {
    "Local write failed. Check space and permissions.".into()
}
fn write_rows(
    out: &mut impl Write,
    page: &Page,
    job: &Export,
    total: &mut usize,
) -> io::Result<()> {
    if page.rows > 1000
        || page.columns.is_empty()
        || page.columns.iter().any(|c| c.cells.len() != page.rows)
        || job.selected.iter().any(|i| *i >= page.rows)
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    for index in 0..page.rows {
        if !job.selected.is_empty() && !job.selected.contains(&index) {
            continue;
        }
        let row = page.columns.iter().map(|c| &c.cells[index]);
        match job.format {
            Format::Csv => csv(out, row.map(|v| v.text.clone()), job.safe)?,
            Format::Json => {
                if *total > 0 {
                    out.write_all(b",")?
                }
                serde_json::to_writer(&mut *out, &row.collect::<Vec<&Cell>>())?;
            }
        }
        *total += 1;
    }
    Ok(())
}
pub fn export_page(path: &Path, job: &Export) -> Result<(), String> {
    write_file(path, job, None, |_| true)
}
type Source<'a> = dyn FnMut(usize) -> Result<Page, String> + 'a;
pub fn export_stream(
    path: &Path,
    job: &Export,
    best_effort: bool,
    mut source: impl FnMut(usize) -> Result<Page, String>,
    progress: impl FnMut(usize) -> bool,
) -> Result<(), String> {
    if !best_effort {
        return Err("No snapshot available. Choose best effort.".into());
    }
    if !job.selected.is_empty() {
        return Err("Use current page to export selected rows".into());
    }
    write_file(path, job, Some(&mut source), progress)
}
fn write_file(
    path: &Path,
    job: &Export,
    source: Option<&mut Source<'_>>,
    mut progress: impl FnMut(usize) -> bool,
) -> Result<(), String> {
    if !job.overwrite && path.exists() {
        return Err("Destination exists. Confirm overwrite first.".into());
    }
    let mut tmp =
        NamedTempFile::new_in(path.parent().ok_or("Invalid destination")?).map_err(file_error)?;
    {
        let mut out = BufWriter::new(tmp.as_file_mut());
        match job.format {
            Format::Csv => csv(
                &mut out,
                job.page.columns.iter().map(|c| c.name.clone()),
                job.safe,
            )
            .map_err(file_error)?,
            Format::Json => write!(
                out,
                "{{\"version\":1,\"scope\":\"{}\",\"schema\":{},\"keys\":{},\"rows\":[",
                if source.is_some() {
                    "live-best-effort"
                } else if job.selected.is_empty() {
                    "page"
                } else {
                    "selection"
                },
                Value::Array(schema(&job.page)),
                json!(job.keys)
            )
            .map_err(file_error)?,
        }
        let mut total = 0;
        if let Some(read) = source {
            let expected = schema(&job.page);
            loop {
                if !progress(total) {
                    return Err("Export cancelled".into());
                }
                let page = read(total)?;
                if schema(&page) != expected {
                    return Err("Schema changed. Export stopped.".into());
                }
                if page.rows == 0 && page.more {
                    return Err("No page progress".into());
                }
                write_rows(&mut out, &page, job, &mut total).map_err(file_error)?;
                if !page.more {
                    break;
                }
            }
        } else {
            write_rows(&mut out, &job.page, job, &mut total).map_err(file_error)?;
        }
        if !progress(total) {
            return Err("Export cancelled".into());
        }
        if job.format == Format::Json {
            out.write_all(b"]}").map_err(file_error)?
        }
        out.flush().map_err(file_error)?;
    }
    tmp.as_file().sync_all().map_err(file_error)?;
    if job.overwrite {
        tmp.persist(path)
    } else {
        tmp.persist_noclobber(path)
    }
    .map_err(|e| file_error(e.error))?;
    Ok(())
}
