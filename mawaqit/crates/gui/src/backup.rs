use anyhow::Context;
use std::io::Write;
use std::path::Path;

pub fn export_backup(out_path: &Path) -> anyhow::Result<()> {
    let file =
        std::fs::File::create(out_path).with_context(|| format!("creating {}", out_path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options: zip::write::FileOptions =
        zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let meta = serde_json::json!({
        "version": 1,
        "exported_at": chrono::Utc::now().to_rfc3339(),
        "app": "mawaqit"
    });
    zip.start_file("backup_meta.json", options)
        .context("creating backup_meta.json in zip")?;
    zip.write_all(meta.to_string().as_bytes())
        .context("writing backup_meta.json")?;

    zip.finish().context("finalising backup zip")?;
    Ok(())
}
