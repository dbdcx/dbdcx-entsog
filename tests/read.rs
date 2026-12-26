//! The functions through `dbdcx-driver`, which answers their requests with the files of tests/answers:
//! the first two records of a real answer.

use std::cell::RefCell;
use std::sync::LazyLock;

use dbdcx::arrow_array::cast::AsArray;
use dbdcx::arrow_array::types::TimestampMicrosecondType;
use dbdcx::arrow_array::{Array, RecordBatch};
use dbdcx::arrow_schema::DataType;
use dbdcx_driver::{Argument, Call, Extension, Host, HttpRequest, HttpResponse, Kind, Output, Result};

static EXTENSION: LazyLock<Extension> = LazyLock::new(|| {
    let path = std::env::var_os("EXTENSION_WASM").expect("EXTENSION_WASM is set by bazel test");
    Extension::load_file(path).unwrap()
});

/// Answers requests with a function that also gets the number of the requests before, and keeps them.
struct Source<F> {
    answer: F,
    requests: RefCell<Vec<HttpRequest>>,
}

impl<F: Fn(&HttpRequest, usize) -> HttpResponse> Source<F> {
    fn new(answer: F) -> Self {
        Self {
            answer,
            requests: RefCell::default(),
        }
    }
}

impl<F: Fn(&HttpRequest, usize) -> HttpResponse> Host for Source<F> {
    fn http(&self, request: HttpRequest) -> Result<HttpResponse> {
        let count = self.requests.borrow().len();
        self.requests.borrow_mut().push(request.clone());
        Ok((self.answer)(&request, count))
    }
}

fn respond(status: u16, body: impl Into<Vec<u8>>) -> HttpResponse {
    HttpResponse {
        status,
        headers: Vec::new(),
        body: body.into(),
    }
}

fn file(name: &str) -> Vec<u8> {
    std::fs::read(format!("tests/answers/{name}")).unwrap()
}

fn text(text: &str) -> Argument {
    Argument::Text(text.into())
}

fn run(function: &str, arguments: impl Into<Vec<Argument>>, host: &dyn Host) -> Result<Output> {
    let mut call = Call::new(Kind::Table, function);
    call.arguments = arguments.into();
    let output = EXTENSION.run(&call, host)?;
    assert_eq!(output.live_http_requests, 0, "every request was dropped");
    Ok(output)
}

fn error(function: &str, arguments: impl Into<Vec<Argument>>, host: &dyn Host) -> String {
    match run(function, arguments, host) {
        Ok(_) => panic!("{function} did not fail"),
        Err(error) => error.0,
    }
}

/// The values of a column as texts, `NULL` for NULL.
fn column(output: &Output, name: &str) -> Vec<String> {
    let values = |batch: RecordBatch| {
        let column = batch
            .column_by_name(name)
            .unwrap_or_else(|| panic!("a column {name}"))
            .clone();
        let value = move |row| {
            if column.is_null(row) {
                "NULL".to_owned()
            } else {
                match column.data_type() {
                    DataType::Timestamp(_, _) => column
                        .as_primitive::<TimestampMicrosecondType>()
                        .value_as_datetime(row)
                        .unwrap()
                        .to_string(),
                    _ => column.as_string::<i32>().value(row).to_owned(),
                }
            }
        };
        (0..batch.num_rows()).map(value).collect::<Vec<_>>()
    };
    output.batches().unwrap().into_iter().flat_map(values).collect()
}

/// Runs a function whose requests go to the URL and are answered with the file, and compares some columns.
fn reads(function: &str, arguments: impl Into<Vec<Argument>>, url: &str, answer: &str, columns: &[(&str, &[&str])]) {
    let source = Source::new(|_, _| respond(200, file(answer)));
    let output = run(function, arguments, &source).unwrap();
    for request in source.requests.borrow().iter() {
        assert!(
            request.method == "GET" && request.url.starts_with(url),
            "{}",
            request.url
        );
    }
    for (name, values) in columns {
        assert_eq!(column(&output, name), *values, "{name}");
    }
}

#[test]
fn reads_entsog_operational_data() {
    reads(
        "entsog_operational_data",
        [text("2026-12-01"), text("2026-12-01")],
        "https://transparency.entsog.eu/api/v1/operationalData.json",
        "entsog_operational_data.json",
        &[
            (
                "id",
                &[
                    "1Physical Flowday2026-12-012026-12-02FI-TSO-0003LNG-00072entrykWh/d",
                    "1Physical Flowday2026-12-012026-12-02AT-TSO-0003ITP-00040entrykWh/d",
                ],
            ),
            ("operatorKey", &["FI-TSO-0003", "AT-TSO-0003"]),
            ("operatorLabel", &["Gasgrid Finland", "TAG"]),
        ],
    );
}

#[test]
fn reads_entsog_interconnections() {
    reads(
        "entsog_interconnections",
        [],
        "https://transparency.entsog.eu/api/v1/interconnections.json",
        "entsog_interconnections.json",
        &[
            (
                "id",
                &[
                    "4InterconnectionsDIS-00001PortugalPT-TSO-0001DIS-00001exitDistribution",
                    "4InterconnectionsDIS-00003TRFDistributionFR-DSO-0001DIS-00003entry",
                ],
            ),
            ("pointKey", &["DIS-00001", "DIS-00003"]),
            ("pointLabel", &["Distribution (PT)", "Distribution (FR North)"]),
        ],
    );
}

#[test]
fn retries_when_the_server_fails() {
    let source = Source::new(|_, count| match count {
        0 | 1 => respond(503, "busy"),
        _ => respond(200, file("entsog_operational_data.json")),
    });
    run(
        "entsog_operational_data",
        [text("2026-12-01"), text("2026-12-01")],
        &source,
    )
    .unwrap();
    let source = Source::new(|_, _| respond(503, "busy"));
    let message = error(
        "entsog_operational_data",
        [text("2026-12-01"), text("2026-12-01")],
        &source,
    );
    assert!(message.contains("HTTP 503") && message.contains("busy"), "{message}");
    assert_eq!(source.requests.borrow().len(), 3);
    let source = Source::new(|_, _| respond(404, "gone"));
    assert!(
        error(
            "entsog_operational_data",
            [text("2026-12-01"), text("2026-12-01")],
            &source
        )
        .contains("HTTP 404")
    );
    assert_eq!(source.requests.borrow().len(), 1);
}

#[test]
fn checks_arguments_without_requests() {
    let source = Source::new(|_, _| panic!("a request"));
    let message = error(
        "entsog_operational_data",
        [text("2026-12-01"), text("2026-12-01"), Argument::Null, text("nothing")],
        &source,
    );
    assert!(message.contains("period_type must be one of"), "{message}");
}
