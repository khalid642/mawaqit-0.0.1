use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetType {
    Eyecare,
    Jamah,
    Tasbih,
    Dua,
    Quran,
    Breathing,
    Reminder,
    Blank,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetManifest {
    pub id: String,
    pub name: String,
    pub widget_type: WidgetType,
    pub version: String,
    #[serde(with = "config_as_json_string")]
    pub config: serde_json::Value,
    pub assets: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl WidgetManifest {
    pub fn new(name: &str, widget_type: WidgetType, config: serde_json::Value) -> Self {
        let now = Utc::now().to_rfc3339();
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.to_string(),
            widget_type,
            version: "1.0".to_string(),
            config,
            assets: Vec::new(),
            created_at: now.clone(),
            updated_at: now,
        }
    }
}

mod config_as_json_string {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use serde_json::Value;

    pub fn serialize<S: Serializer>(v: &Value, s: S) -> Result<S::Ok, S::Error> {
        let json_str = serde_json::to_string(v).map_err(serde::ser::Error::custom)?;
        json_str.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Value, D::Error> {
        let s = String::deserialize(d)?;
        serde_json::from_str(&s).map_err(serde::de::Error::custom)
    }
}
