//! Table functions that read the pages of a JSON API.

use std::marker::PhantomData;

use dbdcx::Error;
use dbdcx::arrow_buffer::Buffer;
use dbdcx::functions::{Description, Function, HostContext, Metadata, RunContext, TableWork, Unit, Worker};
use dbdcx::runtime::logging::Level;
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::{Value, json};

use crate::http::{self, Url, log};
use crate::sources::ORIGIN;
use crate::value::{self, BatchBuilder, Cell, Column, Type};

/// What a function asks for, and the columns of its rows.
pub trait Source: 'static {
    const COLUMNS: &'static [Column];

    /// The URL for the arguments of a call. Planning checks them with it.
    fn url(call: &Metadata) -> Result<Url, Error>;
}

pub struct Read<S>(PhantomData<S>);

impl<S: Source> Function for Read<S> {
    /// The columns are known, so planning needs no requests.
    async fn describe_call(call: &Metadata, _: &HostContext) -> Result<Description, Error> {
        S::url(call)?;
        Ok(Description {
            progress: Unit::Rows,
            ..Description::from_schema(&value::schema(S::COLUMNS))?
        })
    }

    async fn run(call: &Metadata, cx: &mut RunContext) -> Result<(), Error> {
        let work = TableWork::new(read::<S>).constant_state(call.bytes());
        cx.yield_work(work.produces_output()).await?;
        Ok(())
    }
}

async fn read<S: Source>(call: &Buffer, worker: &mut Worker) -> Result<Vec<u8>, Error> {
    let mut url = S::url(&Metadata::parse(call.to_vec())?)?.0;
    let mut batch = BatchBuilder::new(S::COLUMNS);
    let mut rows = 0;
    loop {
        let body = http::get(worker.host(), &url).await?;
        let answer = answer(&body)?;
        rows += answer.items.len();
        emit(answer.items, S::COLUMNS, &mut batch, worker).await?;
        // A page that leads to itself would never end
        match answer.next_path.map(|path| format!("{ORIGIN}/park-api{path}")) {
            Some(next) if next != url => url = next,
            _ => break,
        }
    }
    log(Level::Trace, "read", json!({"rows": rows}));
    Ok(Vec::new())
}

/// A page, and the path of the next one if there is one.
#[derive(Deserialize)]
struct Answer<'a> {
    #[serde(borrow)]
    items: Vec<&'a RawValue>,
    next_path: Option<String>,
}

fn answer(body: &[u8]) -> Result<Answer<'_>, Error> {
    let error = |_| Error::new(format!("the source did not answer a list: {}", http::excerpt(body)));
    serde_json::from_slice(body).map_err(error)
}

/// Emits the rows of records. They are parsed one by one, so mostly their text is in memory.
async fn emit(
    records: Vec<&RawValue>,
    columns: &[Column],
    batch: &mut BatchBuilder,
    worker: &mut Worker,
) -> Result<(), Error> {
    for record in records {
        let record = serde_json::from_str(record.get()).map_err(|e| Error::new(e.to_string()))?;
        batch.add(cells(&record, columns));
        if batch.is_full() {
            batch.emit(worker).await?;
        }
    }
    batch.emit(worker).await
}

/// The values of a record, in the order of the columns.
fn cells<'a>(record: &'a Value, columns: &[Column]) -> Vec<Cell<'a>> {
    let value = |(_, path, kind): &Column| match record.pointer(path)? {
        Value::Null => None,
        Value::String(text) if *kind != Type::Json => Some(text.as_str().into()),
        value => Some(value.to_string().into()),
    };
    columns.iter().map(value).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_texts() {
        let record = json!({"a": "ä \"b\"", "b": 1.5, "c": null, "d": {"e": [1, 2]}});
        let columns = ["/a", "/b", "/c", "/d/e", "/d/f", "/a/b"].map(|path| ("", path, Type::Varchar));
        let expected = [Some("ä \"b\""), Some("1.5"), None, Some("[1,2]"), None, None];
        let cells = cells(&record, &columns);
        assert_eq!(cells.iter().map(|cell| cell.as_deref()).collect::<Vec<_>>(), expected);
    }

    #[test]
    fn another_answer_is_an_error() {
        let message = answer(b"<html>").err().unwrap().0;
        assert_eq!(message, "the source did not answer a list: <html>");
    }
}
