# mobidata-bw

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension. Parking sites with their free places, mostly in
Baden-Württemberg, and charge points for cars in Germany, from MobiData BW.

| Function | |
| --- | --- |
| [`mobidata_parking_sites`](#mobidata_parking_sites) | Parking sites and their free places |
| [`mobidata_charge_points`](#mobidata_charge_points) | Charge points for cars and their state |

An argument that is left out or NULL has its default.

A value that does not have the type of its column is NULL.

## Access

The host has to grant the functions the origin `https://api.mobidata-bw.de`. The source allows requests from other
origins (CORS), so browsers can read it, and needs no key.

## Functions

### mobidata_parking_sites

`mobidata_parking_sites(purpose => …)`: Parking sites and their free places.

```sql
SELECT * FROM mobidata_parking_sites('CAR') LIMIT 10
```

| Argument | Type | Default | |
| --- | --- | --- | --- |
| `purpose` | varchar | all | `CAR`, `BIKE`, `MOTORCYCLE` or `ITEM` |

| Column | Type | |
| --- | --- | --- |
| `id` | bigint | Id of the site. |
| `source_id` | bigint | Id of its source. |
| `original_id` | varchar | Id of the site at the source. |
| `name` | varchar | Name. |
| `operator` | varchar | Who runs the site. |
| `address` | varchar | Address. |
| `type` | varchar | Type, e.g. CAR_PARK, UNDERGROUND or ON_STREET for cars, and STANDS or LOCKERS for bikes. |
| `purpose` | varchar | CAR, BIKE, MOTORCYCLE or ITEM. |
| `capacity` | bigint | Number of places. |
| `has_realtime_data` | boolean | Whether the free places are known and recent. Without, they can be old: see `realtime_updated`. |
| `free_capacity` | bigint | Free places now. |
| `realtime_capacity` | bigint | Places now, if they differ. |
| `opening_status` | varchar | Whether it is open now: OPEN, CLOSED or UNKNOWN. |
| `opening_hours` | varchar | Opening hours in the format of OpenStreetMap. |
| `has_fee` | boolean | Whether parking costs money. |
| `fee_description` | varchar | The fees, mostly in German. |
| `max_height` | bigint | Greatest height of a vehicle, cm. |
| `is_covered` | boolean | Whether it has a roof. |
| `has_lighting` | boolean | Whether it is lit. |
| `municipality_key` | varchar | Official regional key, 12 digits. |
| `latitude` | double | Latitude (WGS84). |
| `longitude` | double | Longitude (WGS84). |
| `url` | varchar | Website of the site. |
| `restrictions` | json | Rules, also for some people or vehicles only, such as the longest stay. |
| `updated` | timestamp with time zone | When the description was updated. |
| `realtime_updated` | timestamp with time zone | When the free places were updated. |

### mobidata_charge_points

`mobidata_charge_points()`: Charge points for cars and their state.

```sql
SELECT * FROM mobidata_charge_points() LIMIT 10
```

| Column | Type | |
| --- | --- | --- |
| `id` | bigint | Id of the station. |
| `source` | varchar | Source, e.g. bnetza_api for the register of the Bundesnetzagentur. |
| `name` | varchar | Name. |
| `operator` | varchar | Who runs the station. |
| `address` | varchar | Street and number. |
| `postal_code` | varchar | Postal code. |
| `city` | varchar | City. |
| `state` | varchar | State. |
| `municipality_key` | varchar | Official regional key, 12 digits. |
| `max_power` | double | Greatest power, W. |
| `start_date` | date | First day of operation. |
| `available` | bigint | Free charge points. |
| `charging` | bigint | Charge points in use. |
| `reserved` | bigint | Reserved charge points. |
| `inoperative` | bigint | Inoperative charge points. |
| `out_of_order` | bigint | Broken charge points. |
| `unknown` | bigint | Charge points with an unknown state. |
| `without_state` | bigint | Charge points whose state is not published. |
| `updated` | timestamp with time zone | When the description was updated. |
| `state_updated` | timestamp with time zone | When the state was updated. |
| `geometry` | varchar | The place as WKT, longitude and latitude (WGS84). |

## How it reads

Planning sends no requests: the columns are part of the extension, and wrong arguments fail there.

The parking sites are read in pages of 1000, each of which has the link to the next one. The charge points are read in
pages of 10,000: the first alone, then up to 4 at a time. A `LIMIT` that the first page meets costs one request.

Requests are sent up to 3 times if they fail or the server answers 500, 502, 503 or 504. Events for the log of the host are
`read`, with the `rows`, and `retry`, with the `url` and the `status`.

## Build and test

`bazel build //:mobidata-bw` builds `bazel-bin/mobidata-bw.wasm`. `bazel test //...` runs the tests, rustfmt and clippy:

- `unit_test` tests the parts of the reader.
- `read_test` runs the compiled extension with `dbdcx-driver`, which answers its requests with short excerpts of real answers
  in `tests/`.
- `hyper_test_chromium` installs the extension in Hyper and plans the functions there. It sends no requests.

### How this repository uses the SDK

The SDK is the Bazel module `dbdcx`, pinned to a commit in `MODULE.bazel`. It brings the rule `dbdcx_rust`, the crate
`dbdcx` with its Arrow crates, the test hosts and the lint tests. Bazel reads some things only from the root module, so
this repository repeats them and has to update them with the pin:

- the Rust toolchain (`MODULE.bazel`)
- `.bazelversion`, and the flags of `.bazelrc`, e.g. for the isolated crates of the SDK
- the SDK workflow commit in `.github/workflows/build.yml` and `.github/workflows/release.yml`

To change the SDK and the extension together, point Bazel to a local checkout in `.bazelrc.user`, which git ignores:

```
common --override_module=dbdcx=/absolute/path/to/dbdc-extension-sdk
```

Afterwards push the SDK, update `commit` in `MODULE.bazel` and in both workflows, and test without the override.

## License

The data:

| Source | License | Attribution |
| --- | --- | --- |
| [MobiData BW](https://www.mobidata-bw.de/) | Data licence Germany – attribution – Version 2.0 (dl-de/by-2-0). The parking sites come from many sources, which can have licences of their own | MobiData BW |
