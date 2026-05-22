# Mawaqit

An Islamic productivity desktop app for i3/X11 on Fedora Linux.

Three binaries in one Cargo workspace:
- **mawaqit-daemon** — background service (prayer engine, scheduler, audio, IPC server, SQLite)
- **mawaqit-overlay** — fullscreen X11 overlay (blurred background, Slint widgets, keyboard/pointer grab)
- **mawaqit-gui** — settings and dashboard (Slint UI, connects to daemon via IPC)

---

## Prerequisites (Fedora)

Install system dependencies before building any phase:

```bash
sudo dnf install -y \
  rust cargo \
  sqlite-devel \
  libX11-devel libXi-devel libXext-devel libXrandr-devel \
  libXfixes-devel libXcomposite-devel \
  alsa-lib-devel pulseaudio-libs-devel \
  fontconfig-devel freetype-devel \
  dbus-devel \
  gcc pkg-config
```

If Rust is not installed via dnf:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

---

## Downloading the code

**From Replit (ZIP):**
1. Click the three-dot menu `⋯` in the Replit file panel
2. Select **Download as zip**
3. Unzip on your machine — the workspace root is inside

**Via git:**
```bash
git clone https://replit.com/@<your-username>/<repl-name>.git mawaqit
cd mawaqit
```

After each phase, pull the latest:
```bash
git pull
```

---

## Phase-by-phase build and test guide

The project is built in phases. After completing each phase in Replit, download the code and follow the steps below for that phase.

---

### Phase 1 — Cargo workspace, shared crate, prayer engine

**What is built:**
- Full Cargo workspace with four crates (daemon, overlay, gui, shared)
- SQLite schema and database wrapper with idempotent migrations
- IPC message types (10 commands, 8 events — MessagePack/rmp_serde)
- Core types (Prayer, PrayerSettings, DailyPrayerTimes, HijriDate, etc.)
- Prayer time engine built from scratch using the NOAA/USNO algorithm
  (no external prayer library — pure Rust, Jean Meeus formulas)
- 10 calculation methods (UmmAlQura, MuslimWorldLeague, Egyptian, Karachi,
  NorthAmerica, Dubai, MoonsightingCommittee, Singapore, Kuwait, Qatar)
- Shafi and Hanafi Asr, high-latitude fallback (seventh-night method)
- Hijri calendar conversion with ±day adjustment
- 19-test suite (10 city accuracy checks, Hijri, IPC, DB)
- Debug example: `cargo run --example debug_times -p mawaqit-shared`

**Build:**
```bash
cd mawaqit
cargo build --workspace
```

**Test:**
```bash
cargo test --workspace
```

Expected output:
```
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured
```

**Status:** COMPLETE — 19/19 tests pass.

**Completion line:** `Phase 1 complete. Ready for Phase 2.`

---

### Phase 2 — Daemon core (scheduler, audio, IPC server)  ✓ COMPLETE

**What is built:**
- `mawaqit-daemon` binary: full entry point with tokio runtime, tracing, signal handling
- `AppState` — thread-safe DB + settings + audio, broadcast event channel
- Unix socket IPC server (length-prefixed MessagePack frames, bidirectional)
- Prayer scheduler — sleeps until next prayer using `tokio::time` (mockable clock)
- Audio engine via rodio (play/stop/is_playing, graceful no-device fallback)
- Command handler for all 10 IPC commands
- `systemd` user unit: `init/mawaqit-daemon.service`

**Build and test:**
```bash
cargo build --workspace
cargo test --workspace
# audio_play_stop is #[ignore]d when no audio device — that is expected
```

**Run the daemon manually:**
```bash
cargo run -p mawaqit-daemon
# Logs to stderr via RUST_LOG=info. Press Ctrl+C to stop.
```

**Install systemd unit (optional):**
```bash
mkdir -p ~/.config/systemd/user
cp mawaqit/init/mawaqit-daemon.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now mawaqit-daemon
systemctl --user status mawaqit-daemon
```

**Status:** COMPLETE — 22/22 tests pass (1 audio test ignored — no device in Replit).

**Completion line:** `Phase 2 complete. Ready for Phase 3.`

---

### Phase 3 — Overlay binary (X11 grab, blur, Slint rendering)  ✓ COMPLETE

**What is built:**
- `mawaqit-overlay` binary: full entry point with tokio runtime and tracing
- `capture_desktop()` — screenshots root window via XGetImage before overlay maps
- `box_blur(img, radius=12)` — two-pass (horizontal + vertical) pure-Rust box blur
- `OverlayWindow` — override-redirect fullscreen X11 window; `_NET_WM_WINDOW_TYPE_SPLASH`;
  `grab_input()` (GrabKeyboard + GrabPointer, retry 5×); `ungrab_input()`
- `SlintOverlay` — Slint `OverlayRoot` component; blurred background image; mode label;
  locked/unlocked; Escape to dismiss; `dismiss_trigger()` for async timer
- `OverlayIpcClient` — connects to daemon socket, waits for `OverlayTrigger` event,
  sends `DismissOverlay` on exit
- Auto-dismiss timer: tokio task fires `slint::invoke_from_event_loop` after `duration_seconds`
- Slint UI: `ui/overlay.slint` — no-frame, always-on-top, FocusScope Escape handler

**Build and test:**
```bash
cargo build --workspace
cargo test --workspace
```

**Trigger overlay manually (daemon must be running):**
```bash
# After Phase 2 daemon is running, send a TriggerOverlay command via your IPC client tool
# or wait for Phase 5 GUI to do it via the settings UI
cargo run -p mawaqit-overlay   # waits for daemon OverlayTrigger event
```

**Status:** COMPLETE — 26/26 tests pass (1 audio test ignored — no device in Replit).

**Completion line:** `Phase 3 complete. Ready for Phase 4.`

---

### Phase 4 — Widget system  ✓ COMPLETE

**What is built:**
- `WidgetManifest` + `WidgetType` (8 variants) in `shared/src/widget.rs`
- `.mwidget` ZIP format: `widget.toml` (TOML manifest) + `assets/` directory
- `export_widget` / `import_widget` — single widget ZIP round-trip
- `export_bulk` / `import_bulk` — outer ZIP of nested `.mwidget` entries
- 8 `default_*_widget()` constructors with correct JSON configs
- 6 Slint widget components in `overlay/ui/widgets/`:
  eyecare, jamah, tasbih (with tap-to-count), breathing (circle-scale),
  reminder, blank

**Build and test:**
```bash
cargo build --workspace
cargo test --workspace
```

**Status:** COMPLETE — 31/31 tests pass (1 audio test ignored — no device in Replit).

**Completion line:** `Phase 4 complete. Ready for Phase 5.`

---

### Phase 5 — GUI dashboard and prayer settings  ✓ COMPLETE

**What is built:**
- `GuiIpcClient` — split-stream IPC (background reader task + write half),
  send_command with exponential-backoff reconnect (1→2→4→…→30s),
  subscribe_events returning `broadcast::Receiver<DaemonEvent>`
- `GuiAppState` — holds prayer times, settings, Hijri date, next prayer;
  testable `_at(now)` variants for deterministic testing
- `ui/dashboard.slint` — dark flat UI: date cards, connection dot, 6 prayer rows
  (next prayer highlighted gold), countdown footer
- `ui/prayer_settings.slint` — form: LineEdit × 2, ComboBox × 2, Hijri stepper ±3, Save
- `ui/main_window.slint` — 900×600 window, 200px sidebar (11 pages, gold active
  indicator), content area: Dashboard/PrayerSettings wired, others placeholder
- `main.rs` — tokio Runtime, optional daemon connect, populate all Slint
  properties, save-settings callback, navigate callback, 60s date refresh

**Build and test:**
```bash
cargo build --workspace
cargo test --workspace
```

**Status:** COMPLETE — 34/34 tests pass (1 audio test ignored — no device in Replit).

**Completion line:** `Phase 5 complete. Ready for Phase 6.`

---

### Phase 6 — GUI remaining settings pages  ✓ COMPLETE

**What is built:**
- Muezzin page (adhan/iqamah toggles, offsets, audio paths)
- Jamah page (Jamah times, overlay config, auto-fire chains)
- Eyecare page (interval/duration selectors, overlay config)
- Zikr page (overlay profiles, schedule types, cron expressions)
- Reminder page (same as Zikr + on_power_on trigger)
- Audio page (folder browser, preview playback)
- Widgets page (create/edit/delete, import/export)
- Logs page (activity + error log tabs)
- Backup page (export/import/reset)
- All pages wired into the main window

**Build and test:**
```bash
cargo build --workspace
cargo test --workspace
cargo run -p mawaqit-gui   # all sidebar pages now functional
```

**Status:** COMPLETE — 38/38 tests pass (1 audio test ignored — no device in Replit).

**Completion line:** `Phase 6 complete. Ready for Phase 7.`

---

### Phase 7 — End-to-end scheduling and overlay modes  ✓ COMPLETE

**What is built:**
- `OverlayDispatcher` — triggers Jamah/Eyecare/Zikr/Reminder overlays from daemon;
  `on_mode_ended` walks the `schedules` table for autofire chains
- `EyecareTimer` — reads `eyecare_interval_minutes` from `config` table, loops with
  tokio::select! (sleep | config-change), resets on every settings update
- Jamah scheduler integration — after each prayer fires, scheduler spawns a task that
  sleeps until the configured Jamah time then calls `trigger_jamah_mode`
- `PowerMonitor` — subscribes to `org.freedesktop.login1.Manager PrepareForSleep` via
  zbus; on resume triggers all `on_power_on` reminder profiles; degrades gracefully
  if D-Bus system bus is unavailable
- `CronScheduler` — parses cron expressions (`cron` crate), sleeps to earliest next
  fire, dispatches per-profile mode; rebuilds schedule list on every config change
- New IPC commands: `GetOverlayProfile` / `GetWidget` (daemon handler + shared types)
- New IPC events: `OverlayProfile(OverlayProfileData)` / `WidgetData(WidgetManifest)`
- Overlay binary now fetches real profile + widget manifests before showing overlay
- 4 new tests: autofire chain, eyecare interval, cron fire, Jamah-after-prayer

**Build and test:**
```bash
cargo build --workspace
cargo test --workspace
```

**Full end-to-end test (manual):**
```bash
# Terminal 1: start daemon
cargo run -p mawaqit-daemon

# Terminal 2: start overlay (waits for trigger)
cargo run -p mawaqit-overlay

# Terminal 3: start GUI, configure a Jamah profile, wait for trigger
cargo run -p mawaqit-gui
```

**Status:** COMPLETE — 42/42 tests pass (1 audio test ignored — no device in Replit).

**Completion line:** `Phase 7 complete. Ready for Phase 8.`

---

### Phase 8 — Polish and packaging  ✓ COMPLETE

**What is built:**
- Runtime `unwrap()`/`expect()` audit — all replaced with `?`, `unwrap_or`, or `unwrap_or_else`
- SQLite versioned migrations — `schema_version` table; `run_versioned_migrations(conn)`
- Backup — `export_backup` (db + assets → ZIP) and `import_backup` (ZIP → db + assets + migrate)
- Log rotation — 30-day event log, 90-day error log; runs on startup then every 24 h
- RPM spec (`packaging/mawaqit.spec`) — full Fedora package with systemd unit and desktop file
- Flatpak manifest (`packaging/com.mawaqit.App.yml`) — x11, pulseaudio, login1 D-Bus
- `.desktop` file (`packaging/mawaqit.desktop`)
- RPM build script (`packaging/build-rpm.sh`) — outputs `.rpm` and `.src.rpm` to `builds/`

**Build (release):**
```bash
cd mawaqit
cargo build --workspace --release
```

Binaries will be at:
```
target/release/mawaqit-daemon
target/release/mawaqit-overlay
target/release/mawaqit-gui
```

**Test:**
```bash
cargo test --workspace
```

**Run the packaging script:**
```bash
chmod +x packaging/build-rpm.sh
./packaging/build-rpm.sh
```

The script always creates a source tarball first:
```
.rpmbuild/SOURCES/mawaqit-0.1.0.tar.gz
```
If `rpmbuild` is installed it continues and writes `.rpm` + `.src.rpm` to
`builds/`. If `rpmbuild` is not installed, the script stops after the tarball.

**Install from the source tarball** (when rpmbuild is unavailable):
```bash
# Extract (contents land in a directory called "mawaqit/")
tar -xzf .rpmbuild/SOURCES/mawaqit-0.1.0.tar.gz
cd mawaqit

# Build
cargo build --workspace --release

# Install binaries and desktop file
sudo install -Dm755 target/release/mawaqit-daemon   /usr/local/bin/mawaqit-daemon
sudo install -Dm755 target/release/mawaqit-overlay  /usr/local/bin/mawaqit-overlay
sudo install -Dm755 target/release/mawaqit-gui      /usr/local/bin/mawaqit-gui
sudo install -Dm644 packaging/mawaqit.desktop       /usr/share/applications/mawaqit.desktop

# Install and enable the systemd user service
mkdir -p ~/.config/systemd/user
cp init/mawaqit-daemon.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now mawaqit-daemon
```

**Install via RPM** (when rpmbuild is available and builds/ contains the .rpm):
```bash
sudo dnf install -y rpm-build   # if not already installed
./packaging/build-rpm.sh
sudo dnf install builds/mawaqit-0.1.0-1.*.x86_64.rpm

# Enable the daemon after RPM install
systemctl --user daemon-reload
systemctl --user enable --now mawaqit-daemon

# Uninstall later
sudo dnf remove mawaqit
```

**Status:** COMPLETE — 46/46 tests pass (1 audio test ignored — no device in Replit).

**Completion line:** `Phase 8 complete. Mawaqit is ready.`

---

## Quick reference

| Command | Purpose |
|---|---|
| `cargo build --workspace` | Build all crates |
| `cargo build --workspace --release` | Release build (Phase 8+) |
| `cargo test --workspace` | Run all tests |
| `cargo run -p mawaqit-daemon` | Run the background daemon |
| `cargo run -p mawaqit-gui` | Run the settings GUI |
| `cargo run -p mawaqit-overlay` | Run the overlay (waits for trigger) |
| `DISPLAY=:99 cargo test --workspace` | Run tests headless via Xvfb |

## Workspace layout

```
mawaqit/
├── Cargo.toml                  ← workspace root
├── crates/
│   ├── daemon/                 ← mawaqit-daemon binary
│   ├── overlay/                ← mawaqit-overlay binary
│   ├── gui/                    ← mawaqit-gui binary
│   └── shared/                 ← shared library (types, prayer engine, IPC, DB)
├── init/
│   └── mawaqit-daemon.service  ← systemd user unit
├── packaging/
│   ├── mawaqit.spec            ← RPM spec (Phase 8)
│   ├── mawaqit.desktop         ← .desktop file (Phase 8)
│   ├── com.mawaqit.App.yml     ← Flatpak manifest (Phase 8)
│   └── build-rpm.sh            ← RPM build script → outputs to builds/
├── builds/                     ← RPM output directory (Phase 8)
├── phases/                     ← phase instruction files (0.txt – 8.txt)
├── chat.txt                    ← conversation log
└── README.md                   ← this file
```
