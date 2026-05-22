use std::{
    fs::File,
    io::{Cursor, Read, Write},
    path::Path,
};

use anyhow::Context;
use zip::{write::FileOptions, CompressionMethod, ZipArchive, ZipWriter};

use crate::widget::WidgetManifest;

pub fn export_widget(
    manifest: &WidgetManifest,
    asset_dir: &Path,
    out_path: &Path,
) -> anyhow::Result<()> {
    let file = File::create(out_path)
        .with_context(|| format!("create widget file {}", out_path.display()))?;
    let mut zip = ZipWriter::new(file);
    let opts = FileOptions::default().compression_method(CompressionMethod::Deflated);

    let toml_str = toml::to_string(manifest).context("serialize manifest to TOML")?;
    zip.start_file("widget.toml", opts).context("start widget.toml entry")?;
    zip.write_all(toml_str.as_bytes()).context("write widget.toml")?;

    for asset in &manifest.assets {
        let asset_path = asset_dir.join(asset);
        let mut asset_file = File::open(&asset_path)
            .with_context(|| format!("open asset {}", asset_path.display()))?;
        let mut buf = Vec::new();
        asset_file.read_to_end(&mut buf).context("read asset")?;

        let entry_name = format!("assets/{}", asset_name(asset));
        zip.start_file(&entry_name, opts)
            .with_context(|| format!("start zip entry {}", entry_name))?;
        zip.write_all(&buf)
            .with_context(|| format!("write zip entry {}", entry_name))?;
    }

    zip.finish().context("finalize widget zip")?;
    Ok(())
}

pub fn import_widget(zip_path: &Path, extract_dir: &Path) -> anyhow::Result<WidgetManifest> {
    let file = File::open(zip_path)
        .with_context(|| format!("open widget file {}", zip_path.display()))?;
    let mut archive = ZipArchive::new(file).context("open zip archive")?;

    let manifest: WidgetManifest = {
        let mut entry = archive.by_name("widget.toml").context("find widget.toml")?;
        let mut toml_str = String::new();
        entry.read_to_string(&mut toml_str).context("read widget.toml")?;
        toml::from_str(&toml_str).context("parse widget.toml")?
    };

    std::fs::create_dir_all(extract_dir)
        .with_context(|| format!("create extract dir {}", extract_dir.display()))?;

    let names: Vec<String> = archive
        .file_names()
        .filter(|n| n.starts_with("assets/"))
        .map(|s| s.to_owned())
        .collect();

    for name in names {
        let mut entry = archive.by_name(&name).context("open asset entry")?;
        let file_name = entry
            .name()
            .trim_start_matches("assets/")
            .to_owned();
        if file_name.is_empty() {
            continue;
        }
        let out_path = extract_dir.join(&file_name);
        let mut out_file = File::create(&out_path)
            .with_context(|| format!("create extracted file {}", out_path.display()))?;
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).context("read asset entry")?;
        out_file.write_all(&buf).context("write extracted asset")?;
    }

    Ok(manifest)
}

pub fn export_bulk(
    manifests: &[WidgetManifest],
    asset_dir: &Path,
    out_path: &Path,
) -> anyhow::Result<()> {
    let file = File::create(out_path)
        .with_context(|| format!("create bulk file {}", out_path.display()))?;
    let mut outer_zip = ZipWriter::new(file);
    let opts = FileOptions::default().compression_method(CompressionMethod::Deflated);

    for manifest in manifests {
        let mut inner_buf: Vec<u8> = Vec::new();
        {
            let cursor = Cursor::new(&mut inner_buf);
            let mut inner_zip = ZipWriter::new(cursor);

            let toml_str = toml::to_string(manifest).context("serialize manifest")?;
            inner_zip.start_file("widget.toml", opts).context("inner widget.toml")?;
            inner_zip.write_all(toml_str.as_bytes()).context("write inner toml")?;

            for asset in &manifest.assets {
                let asset_path = asset_dir.join(asset);
                let mut af = File::open(&asset_path)
                    .with_context(|| format!("open asset {}", asset_path.display()))?;
                let mut buf = Vec::new();
                af.read_to_end(&mut buf).context("read asset")?;
                let entry_name = format!("assets/{}", asset_name(asset));
                inner_zip.start_file(&entry_name, opts).context("inner asset entry")?;
                inner_zip.write_all(&buf).context("write inner asset")?;
            }

            inner_zip.finish().context("finalize inner zip")?;
        }

        let entry_name = format!("{}.mwidget", manifest.id);
        outer_zip
            .start_file(&entry_name, opts)
            .with_context(|| format!("start outer entry {}", entry_name))?;
        outer_zip.write_all(&inner_buf).context("write inner mwidget")?;
    }

    outer_zip.finish().context("finalize bulk zip")?;
    Ok(())
}

pub fn import_bulk(
    zip_path: &Path,
    extract_base_dir: &Path,
) -> anyhow::Result<Vec<WidgetManifest>> {
    let file = File::open(zip_path)
        .with_context(|| format!("open bulk file {}", zip_path.display()))?;
    let mut outer = ZipArchive::new(file).context("open bulk zip")?;

    let names: Vec<String> = outer
        .file_names()
        .filter(|n| n.ends_with(".mwidget"))
        .map(|s| s.to_owned())
        .collect();

    let mut manifests = Vec::new();

    for name in names {
        let widget_id = name.trim_end_matches(".mwidget").to_owned();

        let inner_bytes: Vec<u8> = {
            let mut entry = outer.by_name(&name).context("open mwidget entry")?;
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).context("read mwidget entry")?;
            buf
        };

        let extract_dir = extract_base_dir.join(&widget_id);
        std::fs::create_dir_all(&extract_dir)
            .with_context(|| format!("create extract dir {}", extract_dir.display()))?;

        let tmp_path = extract_base_dir.join(format!("{}.mwidget.tmp", widget_id));
        {
            let mut tmp = File::create(&tmp_path)
                .with_context(|| format!("create temp mwidget {}", tmp_path.display()))?;
            tmp.write_all(&inner_bytes).context("write temp mwidget")?;
        }

        let manifest = import_widget(&tmp_path, &extract_dir)?;
        std::fs::remove_file(&tmp_path).ok();
        manifests.push(manifest);
    }

    Ok(manifests)
}

fn asset_name(asset: &str) -> &str {
    std::path::Path::new(asset)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(asset)
}
