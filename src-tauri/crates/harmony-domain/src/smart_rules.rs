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
