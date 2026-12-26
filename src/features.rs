//! Table functions that read the features of a layer of a GeoServer as GeoJSON.

use std::collections::HashMap;
use std::marker::PhantomData;

use dbdcx::Error;
use dbdcx::arrow_buffer::Buffer;
use dbdcx::functions::{Description, Function, HostContext, Metadata, RunContext, TableWork, Unit, Worker};
use dbdcx::runtime::logging::Level;
use serde::Deserialize;
use serde_json::json;
use serde_json::value::RawValue;

use crate::geometry;
use crate::http::{self, Url, log};
use crate::pages::Pages;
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

/// The features of a page
pub const PAGE_SIZE: u64 = 10_000;

async fn read<S: Source>(call: &Buffer, worker: &mut Worker) -> Result<Vec<u8>, Error> {
    let url = S::url(&Metadata::parse(call.to_vec())?)?;
    let mut pages = Pages::new(worker.host(), url, PAGE_SIZE);
    let mut batch = BatchBuilder::new(S::COLUMNS);
    let mut rows = 0;
    while let Some(body) = pages.next().await? {
        let features = features(&body)?;
        pages.count(features.len() as u64);
        rows += features.len();
        emit(features, S::COLUMNS, &mut batch, worker).await?;
    }
    log(Level::Trace, "read", json!({"rows": rows}));
    Ok(Vec::new())
}

/// Its features are parsed one by one, so only their text is in memory.
#[derive(Deserialize)]
struct Collection<'a> {
    #[serde(borrow)]
    features: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
struct Feature<'a> {
    #[serde(borrow)]
    properties: Option<HashMap<String, &'a RawValue>>,
    #[serde(borrow)]
    geometry: Option<&'a RawValue>,
}

/// The features of an answer. Errors of the server are XML, also with the status 200.
fn features(body: &[u8]) -> Result<Vec<&RawValue>, Error> {
    let error = |_| Error::new(format!("the server did not answer GeoJSON: {}", http::excerpt(body)));
    let collection: Collection = serde_json::from_slice(body).map_err(error)?;
    Ok(collection.features)
}

/// Emits the rows of features.
async fn emit(
    features: Vec<&RawValue>,
    columns: &[Column],
    batch: &mut BatchBuilder,
    worker: &mut Worker,
) -> Result<(), Error> {
    for feature in features {
        batch.add(cells(feature, columns)?);
        if batch.is_full() {
            batch.emit(worker).await?;
        }
    }
    batch.emit(worker).await
}

/// The values of a feature, in the order of the columns.
fn cells<'a>(feature: &'a RawValue, columns: &[Column]) -> Result<Vec<Cell<'a>>, Error> {
    let feature: Feature = serde_json::from_str(feature.get()).map_err(|e| Error::new(e.to_string()))?;
    let properties = feature.properties.unwrap_or_default();
    let value = |(_, property, kind): &Column| {
        if *kind == Type::Geometry {
            let geometry = feature.geometry?;
            return geometry::from_geojson(geometry.get()).map(Into::into);
        }
        match properties.get(*property)?.get() {
            "null" => None,
            text if text.starts_with('"') => serde_json::from_str::<String>(text).ok().map(Into::into),
            number => Some(number.into()),
        }
    };
    Ok(columns.iter().map(value).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_have_features() {
        assert_eq!(features(br#"{"features": [{}, {}]}"#).unwrap().len(), 2);
        let message = features(b"<ows:ExceptionReport>").unwrap_err().0;
        assert_eq!(message, "the server did not answer GeoJSON: <ows:ExceptionReport>");
    }

    #[test]
    fn features_have_properties_and_a_geometry() {
        let json = r#"{"geometry": {"type": "Point", "coordinates": [1, 2]},
            "properties": {"A": "\u00e4", "b": 1.5, "c": null}}"#;
        let feature: &RawValue = serde_json::from_str(json).unwrap();
        let columns = [
            ("a", "A", Type::Varchar),
            ("b", "b", Type::Varchar),
            ("c", "c", Type::Varchar),
            ("d", "d", Type::Varchar),
            ("geometry", "", Type::Geometry),
        ];
        let cells = cells(feature, &columns).unwrap();
        let expected = [Some("ä"), Some("1.5"), None, None, Some("POINT (1 2)")];
        assert_eq!(cells.iter().map(|cell| cell.as_deref()).collect::<Vec<_>>(), expected);
    }
}
