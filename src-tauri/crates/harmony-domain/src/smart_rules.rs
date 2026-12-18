use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchMode {
    All,
    Any,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextOperator {
    Contains,
    NotContains,
    Equals,
    NotEquals,
    StartsWith,
    EndsWith,
    IsEmpty,
    IsNotEmpty,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NumericOperator {
    Equals,
    NotEquals,
    GreaterThan,
    LessThan,
    InRange,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateOperator {
    InLastDays,
    NotInLastDays,
    Before,
    After,
    IsEmpty,
    IsNotEmpty,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnumOperator {
    Equals,
    NotEquals,
    IsEmpty,
    IsNotEmpty,
}

#[allow(clippy::enum_variant_names)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TagOperator {
    HasAny,
    HasAll,
    HasNone,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SmartCondition {
    Text {
        field: String,
        operator: TextOperator,
        #[cfg_attr(feature = "ts", ts(optional))]
        value: Option<String>,
    },
    Numeric {
        field: String,
        operator: NumericOperator,
        #[cfg_attr(feature = "ts", ts(optional))]
        value: Option<f64>,
        #[cfg_attr(feature = "ts", ts(optional))]
        value2: Option<f64>,
    },
    Date {
        field: String,
        operator: DateOperator,
        #[cfg_attr(feature = "ts", ts(optional))]
        value: Option<String>,
    },
    Enum {
        field: String,
        operator: EnumOperator,
        #[cfg_attr(feature = "ts", ts(optional))]
        value: Option<String>,
    },
    Tags {
        operator: TagOperator,
        tag_ids: Vec<String>,
    },
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortDirection {
    Ascending,
    Descending,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartLimit {
    pub count: u32,
    pub sort_field: String,
    pub sort_direction: SortDirection,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartRules {
    pub match_mode: MatchMode,
    pub conditions: Vec<SmartCondition>,
    #[cfg_attr(feature = "ts", ts(optional))]
    pub limit: Option<SmartLimit>,
}

/// Pure field/sort validation, shared by the service (before it writes a smart
/// playlist) and the SQLite query builder. The returned column name is stable
/// metadata about the domain field, not a statement fragment.
pub fn library_field_column(field: &str) -> std::result::Result<&'static str, String> {
    match field {
        "title" => Ok("t.title"),
        "artist" => Ok("t.artist"),
        "album" => Ok("t.album"),
        "genre" => Ok("t.genre"),
        "label" => Ok("t.label"),
        "catalog_number" => Ok("t.catalog_number"),
        "bpm" => Ok("t.bpm"),
        "rating" => Ok("t.rating"),
        "play_count" => Ok("t.play_count"),
        "year" => Ok("t.year"),
        "duration_ms" => Ok("t.duration_ms"),
        "bitrate" => Ok("t.bitrate"),
        "sample_rate" => Ok("t.sample_rate"),
        "date_added" => Ok("t.date_added"),
        "last_played" => Ok("t.last_played"),
        "date_modified" => Ok("t.date_modified"),
        "color" => Ok("t.color"),
        "format" => Ok("t.format"),
        "key" => Ok("t.key"),
        _ => Err(format!("Invalid library field: {field}")),
    }
}

pub fn discovery_field_column(field: &str) -> std::result::Result<&'static str, String> {
    match field {
        "title" => Ok("dr.title"),
        "artist" => Ok("dr.artist"),
        "label" => Ok("dr.label"),
        "source_type" => Ok("dr.source_type"),
        "release_date" => Ok("dr.release_date"),
        "notes" => Ok("dr.notes"),
        "date_added" => Ok("dr.date_added"),
        "date_modified" => Ok("dr.date_modified"),
        _ => Err(format!("Invalid discovery field: {field}")),
    }
}

pub fn library_sort_column(field: &str) -> std::result::Result<&'static str, String> {
    match field {
        "date_added" => Ok("t.date_added"),
        "rating" => Ok("t.rating"),
        "play_count" => Ok("t.play_count"),
        "bpm" => Ok("t.bpm"),
        "title" => Ok("t.title"),
        "artist" => Ok("t.artist"),
        "random" => Ok("RANDOM()"),
        _ => Err(format!("Invalid library sort field: {field}")),
    }
}

pub fn discovery_sort_column(field: &str) -> std::result::Result<&'static str, String> {
    match field {
        "date_added" => Ok("dr.date_added"),
        "title" => Ok("dr.title"),
        "artist" => Ok("dr.artist"),
        "release_date" => Ok("dr.release_date"),
        "random" => Ok("RANDOM()"),
        _ => Err(format!("Invalid discovery sort field: {field}")),
    }
}

/// Validate that smart rules are well-formed for the given context.
pub fn validate_smart_rules(rules: &SmartRules, context: &str) -> std::result::Result<(), String> {
    for condition in &rules.conditions {
        match condition {
            SmartCondition::Text { field, .. }
            | SmartCondition::Numeric { field, .. }
            | SmartCondition::Date { field, .. }
            | SmartCondition::Enum { field, .. } => {
                if context == "discovery" {
                    discovery_field_column(field)?;
                } else {
                    library_field_column(field)?;
                }
            }
            SmartCondition::Tags { .. } => {}
        }
    }
    if let Some(limit) = &rules.limit {
        if context == "discovery" {
            discovery_sort_column(&limit.sort_field)?;
        } else {
            library_sort_column(&limit.sort_field)?;
        }
    }
    Ok(())
}
