use serde_json::json;

use crate::widget::{WidgetManifest, WidgetType};

pub fn default_eyecare_widget() -> WidgetManifest {
    WidgetManifest::new(
        "Eye Care",
        WidgetType::Eyecare,
        json!({
            "interval_minutes": 20,
            "look_distance_meters": 6,
            "duration_seconds": 20
        }),
    )
}

pub fn default_jamah_widget() -> WidgetManifest {
    WidgetManifest::new(
        "Jamah",
        WidgetType::Jamah,
        json!({
            "show_countdown": true,
            "show_prayer_name": true
        }),
    )
}

pub fn default_tasbih_widget() -> WidgetManifest {
    WidgetManifest::new(
        "Tasbih",
        WidgetType::Tasbih,
        json!({
            "dhikr_text": "سبحان الله",
            "target_count": 33,
            "current_count": 0
        }),
    )
}

pub fn default_dua_widget() -> WidgetManifest {
    WidgetManifest::new(
        "Dua",
        WidgetType::Dua,
        json!({
            "arabic_text": "",
            "translation": "",
            "audio_asset": null
        }),
    )
}

pub fn default_quran_widget() -> WidgetManifest {
    WidgetManifest::new(
        "Quran",
        WidgetType::Quran,
        json!({
            "surah": 1,
            "ayah": 1,
            "arabic_text": "بِسْمِ اللَّهِ الرَّحْمَنِ الرَّحِيمِ",
            "translation": "In the name of Allah, the Entirely Merciful, the Especially Merciful.",
            "audio_asset": null
        }),
    )
}

pub fn default_breathing_widget() -> WidgetManifest {
    WidgetManifest::new(
        "Breathing",
        WidgetType::Breathing,
        json!({
            "inhale_seconds": 4,
            "hold_seconds": 4,
            "exhale_seconds": 4,
            "cycles": 3
        }),
    )
}

pub fn default_reminder_widget() -> WidgetManifest {
    WidgetManifest::new(
        "Reminder",
        WidgetType::Reminder,
        json!({
            "title": "",
            "body": "",
            "icon": null
        }),
    )
}

pub fn default_blank_widget() -> WidgetManifest {
    WidgetManifest::new("Blank", WidgetType::Blank, json!({}))
}
