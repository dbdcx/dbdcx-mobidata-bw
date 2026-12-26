//! The functions through `dbdcx-driver`, which answers their requests with the files of tests/answers: the first two
//! records of real answers, with short geometries and texts.

use std::cell::RefCell;
use std::sync::LazyLock;

use dbdcx::arrow_array::cast::AsArray;
use dbdcx::arrow_array::types::{Date32Type, Float64Type, Int64Type, TimestampMicrosecondType};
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

/// The values of a column as texts, `NULL` for NULL. Dates are days since 1970, and times microseconds.
fn column(output: &Output, name: &str) -> Vec<String> {
    let values = |batch: RecordBatch| {
        let column = batch
            .column_by_name(name)
            .unwrap_or_else(|| panic!("a column {name}"))
            .clone();
        let value = move |row| {
            if column.is_null(row) {
                return "NULL".to_owned();
            }
            match column.data_type() {
                DataType::Int64 => column.as_primitive::<Int64Type>().value(row).to_string(),
                DataType::Float64 => column.as_primitive::<Float64Type>().value(row).to_string(),
                DataType::Boolean => column.as_boolean().value(row).to_string(),
                DataType::Date32 => column.as_primitive::<Date32Type>().value(row).to_string(),
                DataType::Timestamp(_, _) => column.as_primitive::<TimestampMicrosecondType>().value(row).to_string(),
                _ => column.as_string::<i32>().value(row).to_owned(),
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
fn reads_mobidata_parking_sites() {
    reads(
        "mobidata_parking_sites",
        [],
        "https://api.mobidata-bw.de/park-api/api/public/v3/parking-sites",
        "mobidata_parking_sites.json",
        &[
            ("id", &["384", "385"]),
            ("source_id", &["7", "7"]),
            ("original_id", &["8", "302"]),
            ("name", &["Parkhaus Flandernstraße", "Parkgarage P2 Marktplatz"]),
            (
                "operator",
                &[
                    "Parkraumgesellschaft Baden-Württemberg mbH",
                    "Parkraumgesellschaft Baden-Württemberg mbH",
                ],
            ),
            (
                "address",
                &[
                    "Flandernstraße 101 A, 73732 Esslingen",
                    "Agnespromenade, 73728 Esslingen",
                ],
            ),
            ("type", &["CAR_PARK", "UNDERGROUND"]),
            ("purpose", &["CAR", "CAR"]),
            ("capacity", &["459", "278"]),
            ("has_realtime_data", &["false", "false"]),
            ("free_capacity", &["NULL", "NULL"]),
            ("realtime_capacity", &["NULL", "NULL"]),
            ("opening_status", &["NULL", "NULL"]),
            ("opening_hours", &["NULL", "NULL"]),
            ("has_fee", &["NULL", "NULL"]),
            ("fee_description", &["NULL", "NULL"]),
            ("max_height", &["185", "200"]),
            ("is_covered", &["NULL", "NULL"]),
            ("has_lighting", &["NULL", "NULL"]),
            ("municipality_key", &["081160019019", "081160019019"]),
            ("latitude", &["48.7448187", "48.7431187"]),
            ("longitude", &["9.321229", "9.3044372"]),
            (
                "url",
                &[
                    "https://www.pbw.de/?menu=parkplatz-finder&search=*8",
                    "https://www.pbw.de/?menu=parkplatz-finder&search=*302",
                ],
            ),
            ("updated", &["1798246897000000", "1798246897000000"]),
            ("realtime_updated", &["1798281702000000", "1798281702000000"]),
        ],
    );
}

#[test]
fn reads_mobidata_charge_points() {
    reads(
        "mobidata_charge_points",
        [],
        "https://api.mobidata-bw.de/geoserver/MobiData-BW/ows",
        "mobidata_charge_points.json",
        &[
            ("id", &["72555", "72557"]),
            ("source", &["bnetza_api", "bnetza_api"]),
            ("name", &["NULL", "NULL"]),
            (
                "operator",
                &[
                    "Stadtwerke Lünen Infrastrukturbau GmbH",
                    "Stadtwerke Lünen Infrastrukturbau GmbH",
                ],
            ),
            ("address", &["Viktoriastr. 5", "Stellenbachstr. 49-51"]),
            ("postal_code", &["44532", "44536"]),
            ("city", &["Lünen", "Lünen"]),
            ("state", &["Nordrhein-Westfalen", "Nordrhein-Westfalen"]),
            ("municipality_key", &["059780024024", "059780024024"]),
            ("max_power", &["11000", "11000"]),
            ("start_date", &["17946", "18686"]),
            ("available", &["0", "0"]),
            ("charging", &["0", "0"]),
            ("reserved", &["0", "0"]),
            ("inoperative", &["0", "0"]),
            ("out_of_order", &["0", "0"]),
            ("unknown", &["0", "0"]),
            ("without_state", &["2", "2"]),
            ("updated", &["1797878396032000", "1797878396127000"]),
            ("state_updated", &["NULL", "NULL"]),
            (
                "geometry",
                &["POINT (7.522998 51.608953)", "POINT (7.459233 51.606021)"],
            ),
        ],
    );
}

#[test]
fn retries_when_the_server_fails() {
    let source = Source::new(|_, count| match count {
        0 | 1 => respond(503, "busy"),
        _ => respond(200, file("mobidata_parking_sites.json")),
    });
    run("mobidata_parking_sites", [], &source).unwrap();
    let source = Source::new(|_, _| respond(503, "busy"));
    let message = error("mobidata_parking_sites", [], &source);
    assert!(message.contains("HTTP 503") && message.contains("busy"), "{message}");
    assert_eq!(source.requests.borrow().len(), 3);
    let source = Source::new(|_, _| respond(404, "gone"));
    assert!(error("mobidata_parking_sites", [], &source).contains("HTTP 404"));
    assert_eq!(source.requests.borrow().len(), 1);
}

#[test]
fn parking_sites_have_the_path_of_the_next_page() {
    let next = "/api/public/v3/parking-sites?limit=1000&start=7";
    let source = Source::new(|_, count| match count {
        0 => respond(200, format!(r#"{{"items": [{{"id": 1}}], "next_path": "{next}"}}"#)),
        _ => respond(200, r#"{"items": [{"id": 7}]}"#),
    });
    let output = run("mobidata_parking_sites", [text("CAR")], &source).unwrap();
    assert_eq!(column(&output, "id"), ["1", "7"]);
    let requests = source.requests.borrow();
    assert_eq!(requests.len(), 2);
    assert!(requests[0].url.ends_with("?limit=1000&purpose=CAR"));
    assert_eq!(requests[1].url, format!("https://api.mobidata-bw.de/park-api{next}"));
    let source = Source::new(|_, _| respond(200, ""));
    assert!(error("mobidata_parking_sites", [text("BUS")], &source).contains("not 'BUS'"));
}

#[test]
fn a_page_that_leads_to_itself_is_the_last() {
    let source = Source::new(|request, _| {
        let path = request.url.strip_prefix("https://api.mobidata-bw.de/park-api").unwrap();
        respond(200, format!(r#"{{"items": [], "next_path": "{path}"}}"#))
    });
    run("mobidata_parking_sites", [], &source).unwrap();
    assert_eq!(source.requests.borrow().len(), 1);
}

#[test]
fn charge_points_have_pages() {
    let feature = r#"{"geometry": null, "properties": {"id": 1}}"#;
    let page = |features: usize| format!(r#"{{"features": [{}]}}"#, vec![feature; features].join(","));
    let source = Source::new(|request, _| {
        let first = request.url.ends_with("&startIndex=0");
        respond(200, page(if first { 10_000 } else { 2 }))
    });
    let output = run("mobidata_charge_points", [], &source).unwrap();
    assert_eq!(column(&output, "id").len(), 10_002);
}
