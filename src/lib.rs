//! MobiData BW: Parking and Charging. sources.rs has what the functions ask for and their columns, json.rs and
//! features.rs their implementation.

mod features;
mod geometry;
mod http;
mod json;
mod pages;
mod sources;
mod time;
mod value;

dbdcx::export! {
    table "mobidata_parking_sites" => json::Read<sources::ParkingSites>,
    table "mobidata_charge_points" => features::Read<sources::ChargePoints>,
}
