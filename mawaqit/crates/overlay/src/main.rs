mod blur;
mod ipc_client;
mod slint_renderer;
mod x11;

#[cfg(test)]
mod tests;

use anyhow::Context;
use tracing::info;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    info!("mawaqit-overlay starting");

    // 1. Connect to daemon IPC
    let mut client = ipc_client::OverlayIpcClient::connect()
        .await
        .context("connect to daemon IPC")?;

    info!("Connected to daemon. Waiting for overlay trigger…");

    // 2. Wait for OverlayTrigger event
    let trigger = client.wait_for_trigger().await.context("wait for trigger")?;

    info!(
        "Overlay triggered: profile={} mode={:?}",
        trigger.profile_id, trigger.mode
    );

    // 3. Fetch overlay profile from daemon
    let profile = client
        .request_profile(&trigger.profile_id)
        .await
        .unwrap_or_else(|e| {
            tracing::warn!(
                "Could not fetch profile {}: {} — using trigger defaults",
                trigger.profile_id,
                e
            );
            mawaqit_shared::types::OverlayProfileData {
                id: trigger.profile_id.clone(),
                name: "Unknown".to_string(),
                mode: trigger.mode.clone(),
                locked: trigger.locked,
                duration_seconds: trigger.duration_seconds,
                widget_ids: Vec::new(),
            }
        });

    info!(
        "Profile loaded: '{}' locked={} duration={}s widgets={}",
        profile.name,
        profile.locked,
        profile.duration_seconds,
        profile.widget_ids.len()
    );

    // 4. Fetch each widget manifest
    let mut widgets = Vec::new();
    for widget_id in &profile.widget_ids {
        match client.request_widget(widget_id).await {
            Ok(w) => {
                info!("Widget loaded: '{}' (type={:?})", w.name, w.widget_type);
                widgets.push(w);
            }
            Err(e) => tracing::warn!("Could not load widget {}: {}", widget_id, e),
        }
    }

    info!(
        "Loaded {}/{} widgets for profile '{}'",
        widgets.len(),
        profile.widget_ids.len(),
        profile.name
    );

    // 5. Screenshot root window (before overlay is shown)
    let screenshot = x11::capture_desktop().context("screenshot desktop")?;

    // 6. Apply box blur (radius 12)
    let blurred = blur::box_blur(&screenshot, 12);

    // 7. Create OverlayWindow (maps and raises the override-redirect window)
    let overlay_win = x11::OverlayWindow::new().context("create OverlayWindow")?;

    // 8. Grab keyboard and pointer
    overlay_win.grab_input().context("grab input")?;

    info!("Input grabbed. Launching Slint overlay…");

    // 9. Launch SlintOverlay using real profile data
    let slint_overlay =
        slint_renderer::SlintOverlay::new(blurred, profile.mode.clone(), profile.locked)
            .context("create SlintOverlay")?;

    // 10. If locked: spawn timer task that auto-dismisses after duration
    if profile.locked {
        let duration = profile.duration_seconds;
        let dismiss = slint_overlay.dismiss_trigger();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(duration)).await;
            info!("Auto-dismissing locked overlay after {}s", duration);
            dismiss();
        });
    }

    // 11. Run Slint event loop (blocks until dismissed via Esc or timer)
    slint_overlay.run().context("Slint event loop")?;

    // 12. Ungrab input, notify daemon, exit
    overlay_win.ungrab_input();

    client
        .send_dismissed()
        .await
        .context("send DismissOverlay to daemon")?;

    info!("Overlay dismissed. Exiting.");
    Ok(())
}
