//! The functions: what they ask the source for, and their columns.

use dbdcx::Error;
use dbdcx::functions::Metadata;

use crate::features::{self, PAGE_SIZE};
use crate::http::Url;
use crate::json;
use crate::value::{Column, Type};

pub const ORIGIN: &str = "https://api.mobidata-bw.de";
const PURPOSES: &[&str] = &["CAR", "BIKE", "MOTORCYCLE", "ITEM"];

/// Parking sites and their free places
pub struct ParkingSites;

impl json::Source for ParkingSites {
    const COLUMNS: &'static [Column] = &[
        ("id", "/id", Type::BigInt),
        ("source_id", "/source_id", Type::BigInt),
        ("original_id", "/original_uid", Type::Varchar),
        ("name", "/name", Type::Varchar),
        ("operator", "/operator_name", Type::Varchar),
        ("address", "/address", Type::Varchar),
        ("type", "/type", Type::Varchar),
        ("purpose", "/purpose", Type::Varchar),
        ("capacity", "/capacity", Type::BigInt),
        ("has_realtime_data", "/has_realtime_data", Type::Boolean),
        ("free_capacity", "/realtime_free_capacity", Type::BigInt),
        ("realtime_capacity", "/realtime_capacity", Type::BigInt),
        ("opening_status", "/realtime_opening_status", Type::Varchar),
        ("opening_hours", "/opening_hours", Type::Varchar),
        ("has_fee", "/has_fee", Type::Boolean),
        ("fee_description", "/fee_description", Type::Varchar),
        ("max_height", "/max_height", Type::BigInt),
        ("is_covered", "/is_covered", Type::Boolean),
        ("has_lighting", "/has_lighting", Type::Boolean),
        ("municipality_key", "/official_region_code", Type::Varchar),
        ("latitude", "/lat", Type::Double),
        ("longitude", "/lon", Type::Double),
        ("url", "/public_url", Type::Varchar),
        ("restrictions", "/restrictions", Type::Json),
        ("updated", "/static_data_updated_at", Type::Timestamp),
        ("realtime_updated", "/realtime_data_updated_at", Type::Timestamp),
    ];

    fn url(call: &Metadata) -> Result<Url, Error> {
        let purpose = call.optional_string_argument(0)?;
        if let Some(purpose) = purpose.as_deref().filter(|purpose| !PURPOSES.contains(purpose)) {
            return Err(Error::new(format!(
                "purpose must be one of {}, not '{purpose}'",
                PURPOSES.join(", ")
            )));
        }
        Ok(Url::new(format!("{ORIGIN}/park-api/api/public/v3/parking-sites"))
            .with("limit", 1000)
            .with_optional("purpose", purpose))
    }
}

/// Charge points for cars and their state
pub struct ChargePoints;

impl features::Source for ChargePoints {
    const COLUMNS: &'static [Column] = &[
        ("id", "id", Type::BigInt),
        ("source", "source", Type::Varchar),
        ("name", "name", Type::Varchar),
        ("operator", "operator_name", Type::Varchar),
        ("address", "address", Type::Varchar),
        ("postal_code", "postal_code", Type::Varchar),
        ("city", "city", Type::Varchar),
        ("state", "state", Type::Varchar),
        ("municipality_key", "official_region_code", Type::Varchar),
        ("max_power", "max_electric_power", Type::Double),
        ("start_date", "go_live_date", Type::Date),
        ("available", "chargepoint_available_count", Type::BigInt),
        ("charging", "chargepoint_charging_count", Type::BigInt),
        ("reserved", "chargepoint_reserved_count", Type::BigInt),
        ("inoperative", "chargepoint_inoperative_count", Type::BigInt),
        ("out_of_order", "chargepoint_outoforder_count", Type::BigInt),
        ("unknown", "chargepoint_unknown_count", Type::BigInt),
        ("without_state", "chargepoint_static_count", Type::BigInt),
        ("updated", "last_updated", Type::Timestamp),
        ("state_updated", "status_last_updated", Type::Timestamp),
        ("geometry", "", Type::Geometry),
    ];

    fn url(_: &Metadata) -> Result<Url, Error> {
        Ok(Url::new(format!("{ORIGIN}/geoserver/MobiData-BW/ows"))
            .with("service", "WFS")
            .with("version", "2.0.0")
            .with("request", "GetFeature")
            .with("typeNames", "MobiData-BW:charge_points")
            .with("outputFormat", "application/json")
            .with("srsName", "EPSG:4326")
            .with("sortBy", "id")
            .with("count", PAGE_SIZE))
    }
}
