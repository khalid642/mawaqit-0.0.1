#[cfg(test)]
mod tests {
    use std::{
        fs,
        io::Write,
        time::{SystemTime, UNIX_EPOCH},
    };

    use serde_json::json;

    use crate::{
        widget::{WidgetManifest, WidgetType},
        widget_defaults::*,
        widget_io::{export_bulk, export_widget, import_bulk, import_widget},
    };

    fn tmp_dir(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let dir = std::env::temp_dir().join(format!("mawaqit_w4_{tag}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn widget_manifest_roundtrip() {
        let manifest = WidgetManifest::new(
            "Test Widget",
            WidgetType::Eyecare,
            json!({ "interval_minutes": 20 }),
        );

        let toml_str = toml::to_string(&manifest).expect("serialize to TOML");
        let restored: WidgetManifest = toml::from_str(&toml_str).expect("deserialize from TOML");

        assert_eq!(manifest.id, restored.id);
        assert_eq!(manifest.name, restored.name);
        assert_eq!(manifest.widget_type, restored.widget_type);
        assert_eq!(manifest.version, restored.version);
        assert_eq!(manifest.config, restored.config);
        assert_eq!(manifest.created_at, restored.created_at);
    }

    #[test]
    fn export_import_no_assets() {
        let dir = tmp_dir("no_assets");
        let manifest = default_eyecare_widget();
        let out_path = dir.join("eyecare.mwidget");

        export_widget(&manifest, &dir, &out_path).expect("export_widget");

        let extract_dir = dir.join("extracted");
        let imported = import_widget(&out_path, &extract_dir).expect("import_widget");

        assert_eq!(manifest.id, imported.id);
        assert_eq!(manifest.name, imported.name);
        assert_eq!(manifest.widget_type, imported.widget_type);
        assert_eq!(manifest.config, imported.config);
    }

    #[test]
    fn export_import_with_asset() {
        let dir = tmp_dir("with_asset");
        let asset_file = dir.join("audio.mp3");
        {
            let mut f = fs::File::create(&asset_file).unwrap();
            f.write_all(&[0u8; 100]).unwrap();
        }

        let mut manifest = default_dua_widget();
        manifest.assets = vec!["audio.mp3".to_string()];

        let out_path = dir.join("dua.mwidget");
        export_widget(&manifest, &dir, &out_path).expect("export_widget with asset");

        let extract_dir = dir.join("extracted");
        let imported = import_widget(&out_path, &extract_dir).expect("import_widget with asset");

        assert_eq!(manifest.id, imported.id);
        assert!(
            extract_dir.join("audio.mp3").exists(),
            "extracted asset should exist"
        );
    }

    #[test]
    fn bulk_export_import() {
        let dir = tmp_dir("bulk");
        let manifests = vec![
            default_eyecare_widget(),
            default_jamah_widget(),
            default_tasbih_widget(),
        ];

        let original_ids: Vec<String> = manifests.iter().map(|m| m.id.clone()).collect();
        let original_types: Vec<&WidgetType> =
            manifests.iter().map(|m| &m.widget_type).collect();

        let bulk_path = dir.join("bulk.zip");
        export_bulk(&manifests, &dir, &bulk_path).expect("export_bulk");

        let extract_base = dir.join("bulk_extracted");
        let imported = import_bulk(&bulk_path, &extract_base).expect("import_bulk");

        assert_eq!(imported.len(), 3, "should have 3 manifests");

        for id in &original_ids {
            assert!(
                imported.iter().any(|m| &m.id == id),
                "missing widget id {id}"
            );
        }
        for wt in &original_types {
            assert!(
                imported.iter().any(|m| &&m.widget_type == wt),
                "missing widget type {:?}",
                wt
            );
        }
    }

    #[test]
    fn default_widgets_all_valid() {
        let widgets = vec![
            default_eyecare_widget(),
            default_jamah_widget(),
            default_tasbih_widget(),
            default_dua_widget(),
            default_quran_widget(),
            default_breathing_widget(),
            default_reminder_widget(),
            default_blank_widget(),
        ];

        let expected_types = vec![
            WidgetType::Eyecare,
            WidgetType::Jamah,
            WidgetType::Tasbih,
            WidgetType::Dua,
            WidgetType::Quran,
            WidgetType::Breathing,
            WidgetType::Reminder,
            WidgetType::Blank,
        ];

        for (w, expected_type) in widgets.iter().zip(expected_types.iter()) {
            assert!(!w.id.is_empty(), "id should not be empty for {:?}", w.widget_type);
            assert!(!w.name.is_empty(), "name should not be empty for {:?}", w.widget_type);
            assert_eq!(&w.widget_type, expected_type);
        }
    }
}
