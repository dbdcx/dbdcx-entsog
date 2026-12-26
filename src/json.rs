//! Table functions that read the records of a JSON API.

use std::collections::HashMap;
use std::marker::PhantomData;

use dbdcx::Error;
use dbdcx::arrow_buffer::Buffer;
use dbdcx::functions::{Description, Function, HostContext, Metadata, RunContext, Unit, Work, Worker};
use dbdcx::runtime::logging::Level;
use serde_json::value::RawValue;
use serde_json::{Value, json};

use crate::http::{self, Url, log};
use crate::value::{self, Column};

/// Rows per output, which must not exceed 16 MiB
const OUTPUT_ROWS: usize = 4 * 1024;

/// What a function asks for, and the columns of the records in the answer.
pub trait Source: 'static {
    const COLUMNS: &'static [Column];
    /// The member of the answer with the records
    const RECORDS: &'static str;

    /// The URL for the arguments of a call.
    fn url(call: &Metadata) -> Result<Url, Error>;
}

pub struct Read<S>(PhantomData<S>);

impl<S: Source> Function for Read<S> {
    /// The columns are known, so planning needs no requests, and no arguments: SQL can compute them later, e.g.
    /// `now()` or an array.
    async fn describe_call(_: &Metadata, _: &HostContext) -> Result<Description, Error> {
        Ok(Description {
            progress: Unit::Rows,
            ..Description::from_schema(&value::schema(S::COLUMNS))?
        })
    }

    async fn run(call: &Metadata, cx: &mut RunContext) -> Result<(), Error> {
        let work = Work::new(read::<S>).constant_state(call.bytes());
        cx.yield_work(work.produces_output()).await?;
        Ok(())
    }
}

async fn read<S: Source>(call: &Buffer, worker: &mut Worker) -> Result<Vec<u8>, Error> {
    let url = S::url(&Metadata::parse(call.to_vec())?)?;
    let body = http::get(worker.host(), &url.0).await?;
    let records = records(&body, S::RECORDS)?;
    log(Level::Trace, "read", json!({"rows": records.len()}));
    for part in records.chunks(OUTPUT_ROWS) {
        let part = part.iter().map(|record| serde_json::from_str(record.get()));
        let part: Vec<Value> = part.collect::<Result<_, _>>().map_err(|e| Error::new(e.to_string()))?;
        worker.yield_rows(&value::rows(&part, S::COLUMNS)?).await?;
        worker.progress(part.len() as u64);
    }
    Ok(Vec::new())
}

/// The texts of the records of an answer, which take less memory than their values.
fn records<'a>(body: &'a [u8], key: &str) -> Result<Vec<&'a RawValue>, Error> {
    let answer: HashMap<String, &RawValue> = serde_json::from_slice(body).unwrap_or_default();
    let records = answer
        .get(key)
        .and_then(|records| serde_json::from_str(records.get()).ok());
    records.ok_or_else(|| Error::new(format!("the source did not answer {key}: {}", http::excerpt(body))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_are_a_list() {
        let count = |body: &str| records(body.as_bytes(), "a").map(|records| records.len());
        assert_eq!(count(r#"{"a": [1, 2]}"#).unwrap(), 2);
        for body in ["<html>", "{}", r#"{"a": 1}"#] {
            assert_eq!(
                count(body).unwrap_err().0,
                format!("the source did not answer a: {body}")
            );
        }
    }
}
