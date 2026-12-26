# entsog

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension. The daily flows and capacities at the points of the European gas network, and the points that connect it, from the Transparency Platform of ENTSOG.

It is a port of the functions for this source in the DuckDB extension [opendata](https://github.com/am2222/duckdb-opendata),
and keeps their names, arguments and columns.

| Function | |
| --- | --- |
| [`entsog_operational_data`](#entsog_operational_data) | ENTSOG gas flows and capacities by point |
| [`entsog_interconnections`](#entsog_interconnections) | ENTSOG gas network interconnections |

An argument that is left out or NULL has its default.

A value that does not have the type of its column is NULL.

## Access

The host has to grant the functions the origin `https://transparency.entsog.eu`. In a browser the source also has to allow requests from other origins (CORS).

## Functions

### entsog_operational_data

`entsog_operational_data(start_date, end_date, indicator => …, period_type => …, operator => …, point => …, direction => …)`: ENTSOG gas flows and capacities by point.

```sql
SELECT * FROM entsog_operational_data('2026-12-01', '2026-12-01') LIMIT 10
```

| Argument | Type | Default | |
| --- | --- | --- | --- |
| `start_date` | varchar | required | first gas day, e.g. 2026-12-01 |
| `end_date` | varchar | required | last gas day, e.g. 2026-12-07 |
| `indicator` | varchar | Physical Flow | what to read, e.g. Physical Flow, Nomination, Renomination, Allocation, GCV, Firm Technical, Firm Booked, Firm Available |
| `period_type` | varchar | day | one row per gas day or per hour; one of day, hour |
| `operator` | varchar |  | operator key, e.g. DE-TSO-0001 |
| `point` | varchar |  | point key, e.g. ITP-00008 |
| `direction` | varchar |  | entry into or exit from the operator's network; one of entry, exit |

| Column | Type | |
| --- | --- | --- |
| `id` | varchar | Record id. |
| `indicator` | varchar | What the value measures, e.g. Physical Flow. |
| `periodType` | varchar | Length of the period: day or hour. |
| `periodFrom` | varchar | Start of the period, ISO 8601 with offset. A gas day starts at 06:00 CET. |
| `periodTo` | varchar | End of the period, ISO 8601 with offset. |
| `operatorKey` | varchar | Key of the transmission system, storage or LNG operator that reports the value. |
| `operatorLabel` | varchar | Name of the operator. |
| `tsoEicCode` | varchar | Energy Identification Code (EIC) of the operator. |
| `pointKey` | varchar | Key of the network point. |
| `pointLabel` | varchar | Name of the network point. |
| `tsoItemIdentifier` | varchar | EIC of the point, as the operator reports it. |
| `pointType` | varchar | Type of the network point. |
| `directionKey` | varchar | entry: gas enters the operator's network; exit: gas leaves it. |
| `value` | double | The value, in the unit of the unit column. NULL when not reported. |
| `unit` | varchar | Unit of the value, e.g. kWh/d. |
| `flowStatus` | varchar | Whether the value is provisional or confirmed. |
| `capacityType` | varchar | Type of capacity, for capacity indicators. |
| `isCamRelevant` | bool | Whether the EU capacity allocation rules (CAM network code) apply to the point. |
| `isCmpRelevant` | bool | Whether the EU congestion management procedures (CMP) apply to the point. |
| `itemRemarks` | varchar | The operator's remarks on the point. |
| `generalRemarks` | varchar | The operator's general remarks. |
| `lastUpdateDateTime` | varchar | When the record was last updated, ISO 8601. |

### entsog_interconnections

`entsog_interconnections()`: ENTSOG gas network interconnections.

```sql
SELECT * FROM entsog_interconnections() LIMIT 10
```

| Column | Type | |
| --- | --- | --- |
| `id` | varchar | Record id. |
| `pointKey` | varchar | Key of the network point (pointKey of the operational data). |
| `pointLabel` | varchar | Name of the network point. |
| `fromCountryKey` | varchar | ISO 3166 alpha-2 code of the country the gas leaves. |
| `fromCountryLabel` | varchar | Country the gas leaves. |
| `fromBzLabel` | varchar | Balancing zone the gas leaves. |
| `fromSystemLabel` | varchar | System the gas leaves. |
| `fromInfrastructureTypeLabel` | varchar | Kind of infrastructure the gas leaves, e.g. Transmission. |
| `fromOperatorKey` | varchar | Key of the operator on the leaving side. |
| `fromOperatorLabel` | varchar | Operator on the leaving side. |
| `fromDirectionKey` | varchar | Direction at the leaving operator: entry or exit. |
| `toCountryKey` | varchar | ISO 3166 alpha-2 code of the country the gas enters. |
| `toCountryLabel` | varchar | Country the gas enters. |
| `toBzLabel` | varchar | Balancing zone the gas enters. |
| `toSystemLabel` | varchar | System the gas enters. |
| `toInfrastructureTypeLabel` | varchar | Kind of infrastructure the gas enters, e.g. Transmission, Storage. |
| `toOperatorKey` | varchar | Key of the operator on the receiving side. |
| `toOperatorLabel` | varchar | Operator on the receiving side. |
| `toDirectionKey` | varchar | Direction at the receiving operator: entry or exit. |
| `validFrom` | varchar | Start of the interconnection's validity. |
| `validto` | varchar | End of the interconnection's validity. |
| `isInvalid` | bool | Whether the interconnection is no longer valid. |

## How it reads

Planning sends no requests: the columns are part of the extension, and wrong arguments fail there.

One request returns all records.
Records are parsed 4096 at a time, because they take several times the memory of their text.

Requests are sent up to 3 times if they fail or the server answers 500, 502, 503 or 504. Events for the log of the host are
`read`, with the `rows`, and `retry`, with the `url` and the `status`.

## Build and test

`bazel build //:entsog` builds `bazel-bin/entsog.wasm`. `bazel test //...` runs the tests, rustfmt and clippy:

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

The functions are from [duckdb-opendata](https://github.com/am2222/duckdb-opendata), which is under the
[MIT license](../LICENSE-duckdb-opendata). The data:

| Source | License | Attribution |
| --- | --- | --- |
| [entsog](https://transparency.entsog.eu/) | ENTSOG Transparency Platform terms (free, attribution required) | ENTSOG Transparency Platform |
