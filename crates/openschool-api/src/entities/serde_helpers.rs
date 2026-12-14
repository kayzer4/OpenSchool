//! Tolerant deserializers for inconsistent school-service JSON fields.

use serde::{Deserialize, Deserializer};

pub(super) fn null_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match value {
        Some(serde_json::Value::String(value)) => value,
        Some(serde_json::Value::Number(value)) => value.to_string(),
        _ => String::new(),
    })
}

pub(super) fn optional_null_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match value {
        Some(serde_json::Value::String(value)) => Some(value),
        Some(serde_json::Value::Number(value)) => Some(value.to_string()),
        Some(serde_json::Value::Null) | None => None,
        _ => None,
    })
}

pub(super) fn flexible_u64<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    match value {
        Some(serde_json::Value::Number(value)) => value
            .as_u64()
            .ok_or_else(|| serde::de::Error::custom("expected an unsigned integer")),
        Some(serde_json::Value::String(value)) => value
            .trim()
            .parse()
            .map_err(|_| serde::de::Error::custom("expected an unsigned integer string")),
        Some(serde_json::Value::Null) | None => {
            Err(serde::de::Error::custom("expected an unsigned integer"))
        }
        Some(_) => Err(serde::de::Error::custom("expected an unsigned integer")),
    }
}

pub(super) fn flexible_u32<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: Deserializer<'de>,
{
    let value = flexible_u64(deserializer)?;
    value
        .try_into()
        .map_err(|_| serde::de::Error::custom("unsigned integer exceeds u32"))
}

pub(super) fn flexible_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match value {
        Some(serde_json::Value::Bool(value)) => value,
        Some(serde_json::Value::Number(value)) => value.as_i64().is_some_and(|value| value != 0),
        Some(serde_json::Value::String(value)) => {
            value == "1" || value.eq_ignore_ascii_case("true")
        }
        Some(serde_json::Value::Array(value)) => !value.is_empty(),
        Some(serde_json::Value::Object(value)) => !value.is_empty(),
        _ => false,
    })
}
