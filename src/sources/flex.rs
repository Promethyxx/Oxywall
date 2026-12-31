use serde::{Deserialize, Deserializer};

pub(super) fn flex<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    flex_opt(d).map(Option::unwrap_or_default)
}

pub(super) fn flex_opt<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::Number(n) => n.as_u64().and_then(|v| u32::try_from(v).ok()),
        serde_json::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}

pub(super) fn flex_id<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => s,
        other => other.to_string(),
    })
}
