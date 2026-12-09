//! Reads an uploaded contact file (CSV or Excel) into a header row and text cells.

use std::io::Cursor;

use calamine::{Reader, open_workbook_auto_from_rs};

pub const MAX_ROWS: usize = 50_000;

#[derive(Debug, Default, PartialEq)]
pub struct Sheet {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

pub fn parse(bytes: &[u8], extension: &str) -> Result<Sheet, String> {
    let mut records = match extension {
        "xlsx" | "xls" => read_workbook(bytes)?,
        _ => read_csv(bytes)?,
    }
    .into_iter()
    .map(|row| row.into_iter().map(|cell| cell.trim().to_owned()).collect::<Vec<_>>())
    .filter(|row| row.iter().any(|cell| !cell.is_empty()));

    let headers = records.next().ok_or("The file is empty.")?;
    let rows: Vec<Vec<String>> = records.collect();

    if rows.is_empty() {
        return Err("The file has a header row but no contacts.".into());
    }
    if rows.len() > MAX_ROWS {
        return Err(format!(
            "The file has {} rows; split it into files of at most {MAX_ROWS}.",
            rows.len()
        ));
    }

    let headers = headers
        .into_iter()
        .enumerate()
        .map(|(index, header)| {
            if header.is_empty() {
                format!("Column {}", index + 1)
            } else {
                header
            }
        })
        .collect();

    Ok(Sheet { headers, rows })
}

fn read_csv(bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let text = String::from_utf8_lossy(bytes);

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter(&text))
        .from_reader(text.as_bytes());

    reader
        .records()
        .map(|record| {
            record
                .map(|record| record.iter().map(str::to_owned).collect())
                .map_err(|error| format!("The CSV couldn't be read: {error}"))
        })
        .collect()
}

/// Excel in some locales saves "CSV" with semicolons, and some exports use tabs.
fn delimiter(text: &str) -> u8 {
    let first_line = text.lines().next().unwrap_or_default();

    b",;\t"
        .iter()
        .copied()
        .max_by_key(|delimiter| first_line.bytes().filter(|byte| byte == delimiter).count())
        .filter(|delimiter| first_line.as_bytes().contains(delimiter))
        .unwrap_or(b',')
}

fn read_workbook(bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes.to_vec()))
        .map_err(|error| format!("The spreadsheet couldn't be read: {error}"))?;

    let range = workbook
        .worksheet_range_at(0)
        .ok_or("The spreadsheet has no sheets.")?
        .map_err(|error| format!("The first sheet couldn't be read: {error}"))?;

    Ok(range
        .rows()
        .map(|row| row.iter().map(ToString::to_string).collect())
        .collect())
}
