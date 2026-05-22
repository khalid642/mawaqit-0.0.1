use anyhow::Context;
use std::io::{Read, Write};
use std::path::Path;
use zip::write::FileOptions;

pub fn export_backup(db_path: &Path, asset_dir: &Path, out_path: &Path) -> anyhow::Result<()> {
    let file = std::fs::File::create(out_path)
        .with_context(|| format!("creating backup file {}", out_path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options: FileOptions = FileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    if db_path.exists() {
        let mut db_bytes = Vec::new();
        std::fs::File::open(db_path)
            .with_context(|| format!("opening database {}", db_path.display()))?
            .read_to_end(&mut db_bytes)
            .context("reading database file")?;
        zip.start_file("mawaqit.db", options)
            .context("adding mawaqit.db to zip")?;
        zip.write_all(&db_bytes).context("writing mawaqit.db to zip")?;
    }

    if asset_dir.exists() {
        add_dir_to_zip(&mut zip, asset_dir, asset_dir, options)?;
    }

    zip.finish().context("finalising backup zip")?;
    Ok(())
}

fn add_dir_to_zip<W: Write + std::io::Seek>(
    zip: &mut zip::ZipWriter<W>,
    base: &Path,
    dir: &Path,
    options: FileOptions,
) -> anyhow::Result<()> {
    let entries = std::fs::read_dir(dir)
        .with_context(|| format!("reading directory {}", dir.display()))?;
    for entry in entries {
        let entry = entry.context("reading directory entry")?;
        let path = entry.path();
        let rel = path.strip_prefix(base).unwrap_or(&path);
        let zip_name = format!("assets/{}", rel.to_string_lossy().replace('\\', "/"));
        if path.is_dir() {
            add_dir_to_zip(zip, base, &path, options)?;
        } else {
            let mut buf = Vec::new();
            std::fs::File::open(&path)
                .with_context(|| format!("opening asset {}", path.display()))?
                .read_to_end(&mut buf)
                .context("reading asset file")?;
            zip.start_file(&zip_name, options)
                .with_context(|| format!("adding {} to zip", zip_name))?;
            zip.write_all(&buf)
                .with_context(|| format!("writing {} to zip", zip_name))?;
        }
    }
    Ok(())
}

pub fn import_backup(zip_path: &Path, db_path: &Path, asset_dir: &Path) -> anyhow::Result<()> {
    let file = std::fs::File::open(zip_path)
        .with_context(|| format!("opening backup {}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(file).context("reading zip archive")?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).context("reading zip entry")?;
        let name = entry.name().to_string();

        if name == "mawaqit.db" {
            if let Some(parent) = db_path.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("creating db dir {}", parent.display()))?;
            }
            let mut out = std::fs::File::create(db_path)
                .with_context(|| format!("creating {}", db_path.display()))?;
            std::io::copy(&mut entry, &mut out).context("writing database from backup")?;
        } else if let Some(rel) = name.strip_prefix("assets/") {
            if rel.is_empty() {
                continue;
            }
            let target = asset_dir.join(rel);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("creating asset dir {}", parent.display()))?;
            }
            let mut out = std::fs::File::create(&target)
                .with_context(|| format!("creating asset {}", target.display()))?;
            std::io::copy(&mut entry, &mut out)
                .with_context(|| format!("writing asset {}", rel))?;
        }
    }

    if db_path.exists() {
        let conn = rusqlite::Connection::open(db_path)
            .with_context(|| format!("opening imported db {}", db_path.display()))?;
        mawaqit_shared::db::run_versioned_migrations(&conn)
            .context("running migrations on imported database")?;
    }

    Ok(())
}
