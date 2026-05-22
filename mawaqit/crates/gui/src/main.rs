slint::include_modules!();
use slint::Model;

mod app_state;
mod backup;
mod ipc_client;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod settings_tests;

use app_state::GuiAppState;
use ipc_client::GuiIpcClient;
use mawaqit_shared::{
    hijri::gregorian_to_hijri,
    ipc::{DaemonCommand, DaemonEvent},
    types::{CalculationMethod, Madhab, MuezzinConfig, Prayer, PrayerSettings},
    widget::{WidgetManifest, WidgetType},
};
use chrono::{Local, NaiveTime};
use std::sync::Arc;
use tokio::sync::Mutex;

pub(crate) fn format_time(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let rt = tokio::runtime::Runtime::new()?;

    let (maybe_client, initial_state) = rt.block_on(async {
        match GuiIpcClient::connect().await {
            Ok(mut client) => {
                let mut state = GuiAppState::new();
                state.connected = true;
                let today = Local::now().date_naive();
                if let Ok(DaemonEvent::PrayerTimes(times)) = client
                    .send_command(DaemonCommand::GetPrayerTimes {
                        date: today.to_string(),
                    })
                    .await
                {
                    state.update_prayer_times(times);
                }
                if let Ok(DaemonEvent::Config(cfg)) =
                    client.send_command(DaemonCommand::GetConfig).await
                {
                    state.update_settings(cfg.prayer_settings);
                }
                let hijri = gregorian_to_hijri(today, 0);
                state.hijri_date = Some(hijri);
                (Some(client), state)
            }
            Err(e) => {
                tracing::warn!("Could not connect to daemon: {}", e);
                (None::<GuiIpcClient>, GuiAppState::new())
            }
        }
    });

    let window = MainWindow::new()?;

    window.set_connected(initial_state.connected);
    window.set_gregorian_date(Local::now().format("%B %d, %Y").to_string().into());

    if let Some(ref h) = initial_state.hijri_date {
        window.set_hijri_date(format!("{} {} {}", h.day, h.month_name, h.year).into());
    }

    if let Some(ref t) = initial_state.prayer_times {
        window.set_fajr_time(format_time(t.fajr).into());
        window.set_sunrise_time(format_time(t.sunrise).into());
        window.set_dhuhr_time(format_time(t.dhuhr).into());
        window.set_asr_time(format_time(t.asr).into());
        window.set_maghrib_time(format_time(t.maghrib).into());
        window.set_isha_time(format_time(t.isha).into());
    }

    if let Some((ref prayer, ref time)) = initial_state.next_prayer {
        window.set_next_prayer_name(prayer_name(prayer).into());
        window.set_next_prayer_time(format_time(*time).into());
        if let Some(mins) = initial_state.next_prayer_in_minutes() {
            window.set_next_prayer_countdown(
                format!("{}h {:02}m", mins / 60, mins % 60).into(),
            );
        }
    }

    if let Some(ref s) = initial_state.prayer_settings {
        window.set_latitude(s.latitude.to_string().into());
        window.set_longitude(s.longitude.to_string().into());
        window.set_calculation_method(method_to_str(&s.method).into());
        window.set_madhab(madhab_to_str(&s.madhab).into());
        window.set_hijri_adjustment(s.hijri_adjustment);
    }

    let client_arc: Arc<Mutex<Option<GuiIpcClient>>> = Arc::new(Mutex::new(maybe_client));

    // ── Prayer settings save ──────────────────────────────────────
    {
        let rt_handle = rt.handle().clone();
        let client_arc = client_arc.clone();
        window.on_save_settings(move |lat, lng, method, madhab, adj| {
            let settings = PrayerSettings {
                latitude: lat.parse().unwrap_or(0.0),
                longitude: lng.parse().unwrap_or(0.0),
                method: str_to_method(&method),
                madhab: str_to_madhab(&madhab),
                hijri_adjustment: adj,
            };
            let client_arc = client_arc.clone();
            rt_handle.spawn(async move {
                let mut guard = client_arc.lock().await;
                if let Some(ref mut c) = *guard {
                    let _ = c
                        .send_command(DaemonCommand::UpdatePrayerSettings(settings))
                        .await;
                }
            });
        });
    }

    // ── Navigate ──────────────────────────────────────────────────
    {
        let window_weak = window.as_weak();
        window.on_navigate(move |page| {
            if let Some(w) = window_weak.upgrade() {
                w.set_active_page(page);
            }
        });
    }

    // ── Muezzin: save ─────────────────────────────────────────────
    {
        let rt_handle = rt.handle().clone();
        let client_arc = client_arc.clone();
        window.on_save_muezzin(move |prayer, adhan_en, iqamah_en, adhan_off, iqamah_off, adhan_path, iqamah_path| {
            let cfg = MuezzinConfig {
                prayer: str_to_prayer(&prayer),
                adhan_enabled: adhan_en,
                iqamah_enabled: iqamah_en,
                adhan_offset_minutes: adhan_off,
                iqamah_offset_minutes: iqamah_off,
                adhan_audio_path: if adhan_path.is_empty() { None } else { Some(adhan_path.to_string()) },
                iqamah_audio_path: if iqamah_path.is_empty() { None } else { Some(iqamah_path.to_string()) },
            };
            let client_arc = client_arc.clone();
            rt_handle.spawn(async move {
                let mut guard = client_arc.lock().await;
                if let Some(ref mut c) = *guard {
                    let _ = c.send_command(DaemonCommand::UpdateMuezzinConfig(cfg)).await;
                }
            });
        });
    }

    // ── Muezzin: preview audio ────────────────────────────────────
    {
        let rt_handle = rt.handle().clone();
        let client_arc = client_arc.clone();
        window.on_preview_muezzin_audio(move |path| {
            if path.is_empty() {
                return;
            }
            let client_arc = client_arc.clone();
            let path = path.to_string();
            rt_handle.spawn(async move {
                let mut guard = client_arc.lock().await;
                if let Some(ref mut c) = *guard {
                    let _ = c.send_command(DaemonCommand::PlayAudio { path }).await;
                }
            });
        });
    }

    // ── Jamah: save times ─────────────────────────────────────────
    {
        let rt_handle = rt.handle().clone();
        let client_arc = client_arc.clone();
        window.on_save_jamah_times(move |times| {
            let prayers = [Prayer::Fajr, Prayer::Dhuhr, Prayer::Asr, Prayer::Maghrib, Prayer::Isha];
            let client_arc = client_arc.clone();
            let time_vec: Vec<String> = times.iter().map(|s| s.to_string()).collect();
            rt_handle.spawn(async move {
                let mut guard = client_arc.lock().await;
                if let Some(ref mut c) = *guard {
                    for (prayer, time) in prayers.iter().zip(time_vec.iter()) {
                        if !time.is_empty() {
                            let _ = c.send_command(DaemonCommand::UpdateJamahTime {
                                prayer: prayer.clone(),
                                time: time.clone(),
                            }).await;
                        }
                    }
                }
            });
        });
    }

    // ── Jamah: overlay config ─────────────────────────────────────
    {
        let rt_handle = rt.handle().clone();
        let client_arc = client_arc.clone();
        window.on_save_jamah_overlay_config(move |widget_ids, duration, locked| {
            let client_arc = client_arc.clone();
            tracing::info!(
                "save_jamah_overlay_config: widget_ids={widget_ids} duration={duration} locked={locked}"
            );
            let _ = (rt_handle.clone(), client_arc);
        });
    }

    // ── Jamah: auto-fire chain ─────────────────────────────────────
    {
        window.on_save_jamah_autofire(move |ids| {
            tracing::info!("save_jamah_autofire: {ids}");
        });
    }

    // ── Eyecare: save config ──────────────────────────────────────
    {
        window.on_save_eyecare_config(move |interval, duration, widget_ids, locked| {
            tracing::info!(
                "save_eyecare_config: interval={interval}min duration={duration}s widgets={widget_ids} locked={locked}"
            );
        });
    }

    // ── Eyecare: auto-fire chain ──────────────────────────────────
    {
        window.on_save_eyecare_autofire(move |ids| {
            tracing::info!("save_eyecare_autofire: {ids}");
        });
    }

    // ── Zikr: create profile ──────────────────────────────────────
    {
        let rt_handle = rt.handle().clone();
        let client_arc = client_arc.clone();
        window.on_create_zikr_profile(move |name, locked, widget_ids, duration, trigger_type, trigger_value| {
            tracing::info!(
                "create_zikr_profile: name={name} locked={locked} widgets={widget_ids} dur={duration} trigger={trigger_type}/{trigger_value}"
            );
            let _ = (rt_handle.clone(), client_arc.clone());
        });
    }

    // ── Zikr: delete profile ──────────────────────────────────────
    {
        window.on_delete_zikr_profile(move |id| {
            tracing::info!("delete_zikr_profile: {id}");
        });
    }

    // ── Reminder: create profile ──────────────────────────────────
    {
        window.on_create_reminder_profile(move |name, locked, widget_ids, duration, trigger_type, trigger_value| {
            tracing::info!(
                "create_reminder_profile: name={name} locked={locked} widgets={widget_ids} dur={duration} trigger={trigger_type}/{trigger_value}"
            );
        });
    }

    // ── Reminder: delete profile ──────────────────────────────────
    {
        window.on_delete_reminder_profile(move |id| {
            tracing::info!("delete_reminder_profile: {id}");
        });
    }

    // ── Audio: set folder ─────────────────────────────────────────
    {
        let window_weak = window.as_weak();
        window.on_set_audio_folder(move |path| {
            tracing::info!("set_audio_folder: {path}");
            if let Some(w) = window_weak.upgrade() {
                let files = scan_audio_files(path.as_str());
                let model: slint::VecModel<slint::SharedString> =
                    slint::VecModel::from(files.into_iter().map(slint::SharedString::from).collect::<Vec<_>>());
                w.set_audio_files(slint::ModelRc::new(model));
            }
        });
    }

    // ── Audio: browse folder ──────────────────────────────────────
    {
        window.on_browse_folder(move || {
            tracing::info!("browse_folder invoked (type path manually)");
        });
    }

    // ── Audio: preview ────────────────────────────────────────────
    {
        let rt_handle = rt.handle().clone();
        let client_arc = client_arc.clone();
        window.on_preview_audio(move |path| {
            let client_arc = client_arc.clone();
            let path = path.to_string();
            rt_handle.spawn(async move {
                let mut guard = client_arc.lock().await;
                if let Some(ref mut c) = *guard {
                    let _ = c.send_command(DaemonCommand::PlayAudio { path }).await;
                }
            });
        });
    }

    // ── Audio: stop ───────────────────────────────────────────────
    {
        let rt_handle = rt.handle().clone();
        let client_arc = client_arc.clone();
        window.on_stop_audio(move || {
            let client_arc = client_arc.clone();
            rt_handle.spawn(async move {
                let mut guard = client_arc.lock().await;
                if let Some(ref mut c) = *guard {
                    let _ = c.send_command(DaemonCommand::StopAudio).await;
                }
            });
        });
    }

    // ── Widgets: create ───────────────────────────────────────────
    {
        let window_weak = window.as_weak();
        window.on_create_widget(move |name, widget_type, config_json| {
            let wtype = str_to_widget_type(widget_type.as_str());
            let config: serde_json::Value =
                serde_json::from_str(config_json.as_str()).unwrap_or(serde_json::Value::Object(Default::default()));
            let manifest = WidgetManifest::new(name.as_str(), wtype, config);
            tracing::info!("create_widget: id={} name={}", manifest.id, manifest.name);
            if let Some(w) = window_weak.upgrade() {
                let mut current: Vec<WidgetEntry> = w.get_widget_list().iter().collect();
                current.push(WidgetEntry {
                    id: manifest.id.clone().into(),
                    name: manifest.name.clone().into(),
                    widget_type: widget_type_to_str(&manifest.widget_type).into(),
                });
                let model = slint::VecModel::from(current);
                w.set_widget_list(slint::ModelRc::new(model));
            }
        });
    }

    // ── Widgets: delete ───────────────────────────────────────────
    {
        let window_weak = window.as_weak();
        window.on_delete_widget(move |id| {
            if let Some(w) = window_weak.upgrade() {
                let updated: Vec<WidgetEntry> =
                    w.get_widget_list().iter().filter(|e| e.id != id).collect();
                let model = slint::VecModel::from(updated);
                w.set_widget_list(slint::ModelRc::new(model));
            }
        });
    }

    // ── Widgets: export single ────────────────────────────────────
    {
        window.on_export_widget(move |id| {
            tracing::info!("export_widget: {id}");
        });
    }

    // ── Widgets: import ───────────────────────────────────────────
    {
        window.on_import_widget(move |path| {
            tracing::info!("import_widget: {path}");
        });
    }

    // ── Widgets: export all ───────────────────────────────────────
    {
        window.on_export_all(move || {
            tracing::info!("export_all widgets");
        });
    }

    // ── Logs: clear ───────────────────────────────────────────────
    {
        let window_weak = window.as_weak();
        window.on_clear_logs(move || {
            if let Some(w) = window_weak.upgrade() {
                let empty_activity: slint::VecModel<ActivityEntry> = slint::VecModel::from(vec![]);
                let empty_error: slint::VecModel<ErrorEntry> = slint::VecModel::from(vec![]);
                w.set_activity_log(slint::ModelRc::new(empty_activity));
                w.set_error_log(slint::ModelRc::new(empty_error));
            }
        });
    }

    // ── Logs: export ─────────────────────────────────────────────
    {
        window.on_export_logs(move || {
            tracing::info!("export_logs");
        });
    }

    // ── Backup: export ────────────────────────────────────────────
    {
        let window_weak = window.as_weak();
        window.on_export_backup(move || {
            let out = std::env::var("XDG_DATA_HOME")
                .map(|d| std::path::PathBuf::from(d).join("mawaqit").join("backup.zip"))
                .unwrap_or_else(|_| {
                    dirs_path().join("mawaqit_backup.zip")
                });
            match backup::export_backup(&out) {
                Ok(()) => {
                    tracing::info!("backup exported to {}", out.display());
                    let ts = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                    if let Some(w) = window_weak.upgrade() {
                        w.set_last_backup_time(ts.into());
                    }
                }
                Err(e) => tracing::error!("backup export failed: {e}"),
            }
        });
    }

    // ── Backup: import ────────────────────────────────────────────
    {
        window.on_import_backup(move |path| {
            tracing::info!("import_backup: {path}");
        });
    }

    // ── Backup: reset defaults ────────────────────────────────────
    {
        window.on_reset_defaults(move || {
            tracing::info!("reset_defaults invoked");
        });
    }

    // ── 60s date refresh ──────────────────────────────────────────
    {
        let window_weak = window.as_weak();
        rt.spawn(async move {
            loop {
                tokio::time::sleep(tokio::time::Duration::from_secs(60)).await;
                let today = Local::now();
                let gregorian = today.format("%B %d, %Y").to_string();
                let d = today.date_naive();
                let hijri = gregorian_to_hijri(d, 0);
                let hijri_str = format!("{} {} {}", hijri.day, hijri.month_name, hijri.year);
                let w = window_weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = w.upgrade() {
                        win.set_gregorian_date(gregorian.into());
                        win.set_hijri_date(hijri_str.into());
                    }
                });
            }
        });
    }

    window.run()?;
    Ok(())
}

fn dirs_path() -> std::path::PathBuf {
    std::env::var("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("/tmp"))
}

fn scan_audio_files(folder: &str) -> Vec<String> {
    let extensions = ["mp3", "wav", "ogg", "flac", "aac"];
    let Ok(entries) = std::fs::read_dir(folder) else {
        return vec![];
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if extensions.contains(&ext.to_lowercase().as_str()) {
                    files.push(path.to_string_lossy().to_string());
                }
            }
        }
    }
    files.sort();
    files
}

fn prayer_name(p: &Prayer) -> &'static str {
    match p {
        Prayer::Fajr => "Fajr",
        Prayer::Dhuhr => "Dhuhr",
        Prayer::Asr => "Asr",
        Prayer::Maghrib => "Maghrib",
        Prayer::Isha => "Isha",
    }
}

fn str_to_prayer(s: &str) -> Prayer {
    match s {
        "Fajr" => Prayer::Fajr,
        "Dhuhr" => Prayer::Dhuhr,
        "Asr" => Prayer::Asr,
        "Maghrib" => Prayer::Maghrib,
        _ => Prayer::Isha,
    }
}

fn method_to_str(m: &CalculationMethod) -> &'static str {
    match m {
        CalculationMethod::MuslimWorldLeague => "MuslimWorldLeague",
        CalculationMethod::NorthAmerica => "NorthAmerica",
        CalculationMethod::UmmAlQura => "UmmAlQura",
        CalculationMethod::Egyptian => "Egyptian",
        CalculationMethod::Karachi => "Karachi",
        CalculationMethod::MoonsightingCommittee => "MoonsightingCommittee",
        CalculationMethod::Dubai => "Dubai",
        CalculationMethod::Kuwait => "Kuwait",
        CalculationMethod::Qatar => "Qatar",
        CalculationMethod::Singapore => "Singapore",
    }
}

fn str_to_method(s: &str) -> CalculationMethod {
    match s {
        "NorthAmerica" => CalculationMethod::NorthAmerica,
        "UmmAlQura" => CalculationMethod::UmmAlQura,
        "Egyptian" => CalculationMethod::Egyptian,
        "Karachi" => CalculationMethod::Karachi,
        "MoonsightingCommittee" => CalculationMethod::MoonsightingCommittee,
        "Dubai" => CalculationMethod::Dubai,
        "Kuwait" => CalculationMethod::Kuwait,
        "Qatar" => CalculationMethod::Qatar,
        "Singapore" => CalculationMethod::Singapore,
        _ => CalculationMethod::MuslimWorldLeague,
    }
}

fn madhab_to_str(m: &Madhab) -> &'static str {
    match m {
        Madhab::Shafi => "Shafi",
        Madhab::Hanafi => "Hanafi",
    }
}

fn str_to_madhab(s: &str) -> Madhab {
    match s {
        "Hanafi" => Madhab::Hanafi,
        _ => Madhab::Shafi,
    }
}

fn str_to_widget_type(s: &str) -> WidgetType {
    match s {
        "eyecare" => WidgetType::Eyecare,
        "jamah" => WidgetType::Jamah,
        "tasbih" => WidgetType::Tasbih,
        "dua" => WidgetType::Dua,
        "quran" => WidgetType::Quran,
        "breathing" => WidgetType::Breathing,
        "reminder" => WidgetType::Reminder,
        _ => WidgetType::Blank,
    }
}

fn widget_type_to_str(wt: &WidgetType) -> &'static str {
    match wt {
        WidgetType::Eyecare => "eyecare",
        WidgetType::Jamah => "jamah",
        WidgetType::Tasbih => "tasbih",
        WidgetType::Dua => "dua",
        WidgetType::Quran => "quran",
        WidgetType::Breathing => "breathing",
        WidgetType::Reminder => "reminder",
        WidgetType::Blank => "blank",
    }
}
