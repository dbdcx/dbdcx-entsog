//! The functions: what they ask the source for, and their columns.

use dbdcx::Error;
use dbdcx::arrow_array::Array;
use dbdcx::arrow_array::cast::AsArray;
use dbdcx::arrow_array::types::Date64Type;
use dbdcx::functions::Metadata;

use crate::http::Url;
use crate::json::Source;
use crate::value::{Column, Type};

/// A date as `YYYY-MM-DD`; None if it is NULL.
fn date(call: &Metadata, position: usize) -> Result<Option<String>, Error> {
    let argument = call.constant_argument(position)?;
    if argument.is_null(0) {
        return Ok(None);
    }
    let date = argument.as_primitive::<Date64Type>().value_as_date(0);
    Ok(Some(date.ok_or("the date is out of range")?.to_string()))
}

/// ENTSOG gas flows and capacities by point
pub struct OperationalData;

impl Source for OperationalData {
    const COLUMNS: &'static [Column] = &[
        ("id", Type::Varchar),
        ("indicator", Type::Varchar),
        ("periodType", Type::Varchar),
        ("periodFrom", Type::Timestamp),
        ("periodTo", Type::Timestamp),
        ("operatorKey", Type::Varchar),
        ("operatorLabel", Type::Varchar),
        ("tsoEicCode", Type::Varchar),
        ("pointKey", Type::Varchar),
        ("pointLabel", Type::Varchar),
        ("tsoItemIdentifier", Type::Varchar),
        ("pointType", Type::Varchar),
        ("directionKey", Type::Varchar),
        ("value", Type::Double),
        ("unit", Type::Varchar),
        ("flowStatus", Type::Varchar),
        ("capacityType", Type::Varchar),
        ("isCamRelevant", Type::Bool),
        ("isCmpRelevant", Type::Bool),
        ("itemRemarks", Type::Varchar),
        ("generalRemarks", Type::Varchar),
        ("lastUpdateDateTime", Type::Timestamp),
    ];
    const RECORDS: &'static str = "operationalData";

    fn url(call: &Metadata) -> Result<Url, Error> {
        Ok(Url::new("https://transparency.entsog.eu/api/v1/operationalData.json")
            .with("limit", "-1")
            .with("timezone", "CET")
            .with("from", date(call, 0)?.ok_or("start_date must not be NULL")?)
            .with("to", date(call, 1)?.ok_or("end_date must not be NULL")?)
            .with(
                "indicator",
                call.optional_string_argument(2)?
                    .unwrap_or_else(|| "Physical Flow".into()),
            )
            .with(
                "periodType",
                one_of("period_type", call.optional_string_argument(3)?, &["day", "hour"])?
                    .unwrap_or_else(|| "day".into()),
            )
            .with_optional("operatorKey", call.optional_string_argument(4)?)
            .with_optional("pointKey", call.optional_string_argument(5)?)
            .with_optional(
                "directionKey",
                one_of("direction", call.optional_string_argument(6)?, &["entry", "exit"])?,
            ))
    }
}

/// ENTSOG gas network interconnections
pub struct Interconnections;

impl Source for Interconnections {
    const COLUMNS: &'static [Column] = &[
        ("id", Type::Varchar),
        ("pointKey", Type::Varchar),
        ("pointLabel", Type::Varchar),
        ("fromCountryKey", Type::Varchar),
        ("fromCountryLabel", Type::Varchar),
        ("fromBzLabel", Type::Varchar),
        ("fromSystemLabel", Type::Varchar),
        ("fromInfrastructureTypeLabel", Type::Varchar),
        ("fromOperatorKey", Type::Varchar),
        ("fromOperatorLabel", Type::Varchar),
        ("fromDirectionKey", Type::Varchar),
        ("toCountryKey", Type::Varchar),
        ("toCountryLabel", Type::Varchar),
        ("toBzLabel", Type::Varchar),
        ("toSystemLabel", Type::Varchar),
        ("toInfrastructureTypeLabel", Type::Varchar),
        ("toOperatorKey", Type::Varchar),
        ("toOperatorLabel", Type::Varchar),
        ("toDirectionKey", Type::Varchar),
        ("validFrom", Type::Varchar),
        ("validto", Type::Varchar),
        ("isInvalid", Type::Bool),
    ];
    const RECORDS: &'static str = "interconnections";

    fn url(_: &Metadata) -> Result<Url, Error> {
        Ok(Url::new("https://transparency.entsog.eu/api/v1/interconnections.json").with("limit", "-1"))
    }
}

/// The value if it is one of these. The source would ignore others or answer an error that does not name them.
fn one_of(name: &str, value: Option<String>, values: &[&str]) -> Result<Option<String>, Error> {
    match value {
        Some(value) if !values.contains(&value.as_str()) => Err(Error::new(format!(
            "{name} must be one of {}, not '{value}'",
            values.join(", ")
        ))),
        value => Ok(value),
    }
}
