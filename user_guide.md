# Mawaqit — User Guide

Mawaqit is an Islamic productivity desktop app for Linux (i3/X11, Fedora).
It keeps prayer times, reminders, eyecare breaks, and dhikr sessions on
your desktop without needing a browser or internet connection.

---

## Table of Contents

1. [Overview](#overview)
2. [Installation](#installation)
3. [Starting the App](#starting-the-app)
4. [The Dashboard](#the-dashboard)
5. [Prayer Settings](#prayer-settings)
6. [Muezzin (Adhan & Iqamah)](#muezzin-adhan--iqamah)
7. [Jamah Times](#jamah-times)
8. [Eyecare](#eyecare)
9. [Zikr](#zikr)
10. [Reminders](#reminders)
11. [Audio](#audio)
12. [Widgets](#widgets)
13. [Logs](#logs)
14. [Backup & Restore](#backup--restore)
15. [The Overlay](#the-overlay)
16. [Overlay Modes](#overlay-modes)
17. [Widget Types](#widget-types)
18. [Auto-Fire Chains](#auto-fire-chains)
19. [Running as a System Service](#running-as-a-system-service)
20. [Troubleshooting](#troubleshooting)

---

## Overview

Mawaqit has three parts that work together:

| Component | What it does |
|---|---|
| **mawaqit-daemon** | Background service. Calculates prayer times, runs the scheduler, plays audio, and serves all other components via a Unix socket. |
| **mawaqit-gui** | Settings and dashboard window. The main interface you interact with daily. |
| **mawaqit-overlay** | Fullscreen overlay (like a lock screen). Appears automatically at prayer, Jamah, eyecare, Zikr, and reminder times. |

The daemon must be running for the GUI and overlay to work. You normally run
the daemon as a systemd user service so it starts automatically on login.

---

## Installation

### System requirements

- Fedora Linux (or any systemd-based X11 distribution)
- i3 window manager (other X11 WMs also work)
- Rust toolchain (stable, `rustup` recommended)

There are three ways to install Mawaqit, described below. Pick the one that
matches what you have available.

---

### Option A — Install from the source tarball (most common)

When you run `packaging/build-rpm.sh`, the script always creates a source
tarball first:

```
.rpmbuild/SOURCES/mawaqit-0.1.0.tar.gz
```

If `rpmbuild` is not installed (or you just want a plain binary install), you
can build and install directly from that tarball.

**Step 1 — Install Rust (if not already installed)**

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

**Step 2 — Install system build dependencies**

```bash
sudo dnf install -y \
  sqlite-devel \
  libX11-devel libXi-devel libXext-devel libXrandr-devel \
  libXfixes-devel libXcomposite-devel \
  alsa-lib-devel pulseaudio-libs-devel \
  fontconfig-devel freetype-devel \
  dbus-devel \
  gcc pkg-config
```

**Step 3 — Extract the tarball**

```bash
# The tarball is inside .rpmbuild/SOURCES/ in the repo root.
# Replace 0.1.0 with the version shown in the filename.
tar -xzf .rpmbuild/SOURCES/mawaqit-0.1.0.tar.gz
cd mawaqit
```

The archive extracts into a directory called `mawaqit/`.

**Step 4 — Build**

```bash
cargo build --workspace --release
```

This compiles all three binaries. Expect a few minutes on first run while
Cargo downloads and compiles dependencies.

**Step 5 — Install binaries and supporting files**

```bash
sudo install -Dm755 target/release/mawaqit-daemon   /usr/local/bin/mawaqit-daemon
sudo install -Dm755 target/release/mawaqit-overlay  /usr/local/bin/mawaqit-overlay
sudo install -Dm755 target/release/mawaqit-gui      /usr/local/bin/mawaqit-gui
sudo install -Dm644 packaging/mawaqit.desktop       /usr/share/applications/mawaqit.desktop
```

**Step 6 — Install the systemd user service**

```bash
mkdir -p ~/.config/systemd/user
cp init/mawaqit-daemon.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now mawaqit-daemon
```

Verify the daemon started:

```bash
systemctl --user status mawaqit-daemon
```

---

### Option B — Install via RPM (requires rpmbuild)

If `rpmbuild` is installed, `build-rpm.sh` produces a proper Fedora package
in the `builds/` directory. Install it with `dnf`:

**Step 1 — Install rpmbuild**

```bash
sudo dnf install -y rpm-build
```

**Step 2 — Install build dependencies** (same as Option A Step 2 above)

**Step 3 — Run the build script**

```bash
chmod +x packaging/build-rpm.sh
./packaging/build-rpm.sh
```

When it finishes you will see something like:

```
==> RPMs written to /path/to/repo/builds:
    mawaqit-0.1.0-1.fc40.x86_64.rpm
    mawaqit-0.1.0-1.fc40.src.rpm
```

**Step 4 — Install the RPM**

```bash
sudo dnf install builds/mawaqit-0.1.0-1.*.x86_64.rpm
```

`dnf` automatically resolves runtime dependencies. The RPM installs the three
binaries to `/usr/bin/`, the systemd unit, and the desktop entry. After
installation, enable the daemon:

```bash
systemctl --user daemon-reload
systemctl --user enable --now mawaqit-daemon
```

To uninstall later:

```bash
sudo dnf remove mawaqit
```

---

### Option C — Build and run from source (no install)

This is useful for development or quick testing without installing anything
system-wide.

```bash
# Install system libraries (Step 2 above), then:
cd mawaqit
cargo build --workspace --release

# Run the daemon in one terminal
./target/release/mawaqit-daemon

# Run the overlay in another terminal
./target/release/mawaqit-overlay

# Open the GUI in a third terminal
./target/release/mawaqit-gui
```

---

### What the build script actually does

```
packaging/build-rpm.sh
  │
  ├─ 1. Creates .rpmbuild/SOURCES/mawaqit-0.1.0.tar.gz
  │       (full source tree, excludes .git / target / builds)
  │
  └─ 2. Calls rpmbuild -ba packaging/mawaqit.spec
          ├─ If rpmbuild succeeds → builds/ contains .rpm + .src.rpm
          └─ If rpmbuild is missing → script stops after step 1;
               install manually from the .tar.gz (Option A above)
```

---

## Starting the App

### Quick start (manual, for testing)

Open three terminals:

```bash
# Terminal 1 — start the daemon (keep it running)
mawaqit-daemon

# Terminal 2 — start the overlay listener (keep it running)
mawaqit-overlay

# Terminal 3 — open the GUI
mawaqit-gui
```

The daemon logs to stderr. Set `RUST_LOG=debug` for verbose output.

### Normal use — systemd user service

See [Running as a System Service](#running-as-a-system-service) for the
recommended setup. Once the service is enabled, you only need to launch
`mawaqit-overlay` and `mawaqit-gui` as needed (or add them to your i3 config).

---

## The Dashboard

The Dashboard is the first page in the GUI sidebar. It shows:

- **Today's date** — Gregorian and Hijri calendars side by side
- **Connection status** — a coloured dot indicates whether the GUI is
  connected to the daemon (green = connected, grey = not connected)
- **Prayer times** — all six times (Fajr, Sunrise, Dhuhr, Asr, Maghrib, Isha)
  for today, with the next upcoming prayer highlighted in gold
- **Countdown** — minutes remaining until the next prayer

The prayer times refresh automatically every 60 seconds. If the daemon is
not running the GUI still opens, but prayer times and connection status will
be unavailable until the daemon starts.

---

## Prayer Settings

**Sidebar → Prayer Settings**

Configure where and how prayer times are calculated.

| Field | Description |
|---|---|
| **Latitude** | Your location latitude (e.g. `21.3891` for Mecca) |
| **Longitude** | Your location longitude (e.g. `39.8579` for Mecca) |
| **Calculation method** | See table below |
| **Madhab** | Shafi (standard Asr shadow factor 1) or Hanafi (later Asr, shadow factor 2) |
| **Hijri adjustment** | Shift the Hijri date by −3 to +3 days to match your local moon sighting |

### Calculation methods

| Method | Fajr | Isha | Used in |
|---|---|---|---|
| Umm al-Qura | 18.5° | 90 min after sunset | Saudi Arabia |
| Muslim World League | 18° | 17° | Europe, Far East |
| Egyptian | 19.5° | 17.5° | Egypt, Africa |
| Karachi (UIAF) | 18° | 18° | Pakistan, Afghanistan |
| North America (ISNA) | 15° | 15° | USA, Canada |
| Dubai | 18.2° | 18.2° | UAE |
| Moonsighting Committee | 18° | 18° | Global |
| Singapore | 20° | 18° | Singapore, Malaysia |
| Kuwait | 18° | 17.5° | Kuwait |
| Qatar | 18° | 90 min after sunset | Qatar |

Press **Save** to apply changes. The scheduler recalculates immediately.

---

## Muezzin (Adhan & Iqamah)

**Sidebar → Muezzin**

Control the adhan (call to prayer) and iqamah for each of the five prayers.

For each prayer you can set:

- **Adhan enabled** — play the adhan audio at prayer time
- **Adhan offset** — play the adhan N minutes before or after the calculated time
- **Adhan audio path** — full path to an `.mp3` or `.wav` adhan file
- **Iqamah enabled** — play the iqamah audio after the adhan
- **Iqamah offset** — delay between adhan and iqamah (minutes)
- **Iqamah audio path** — path to the iqamah audio file

If no audio path is set for a prayer, that prayer's adhan/iqamah is skipped silently.

---

## Jamah Times

**Sidebar → Jamah**

Set the congregation (Jamah) time for each prayer. When a Jamah time is
configured, the daemon automatically triggers the Jamah overlay mode at
that time after the prayer fires.

| Field | Description |
|---|---|
| **Prayer** | Which of the five prayers |
| **Jamah time** | Local time in HH:MM format (e.g. `13:15`) |
| **Overlay duration** | How long the Jamah overlay stays on screen (seconds) |
| **Locked** | If checked, the overlay cannot be dismissed early |

The overlay can also be triggered manually from this page.

**Auto-fire chain** — you can configure a profile to automatically trigger
the next overlay when the Jamah overlay ends. See [Auto-Fire Chains](#auto-fire-chains).

---

## Eyecare

**Sidebar → Eyecare**

Protect your eyes with timed screen breaks following the 20-20-20 rule
(or any interval you choose).

| Field | Description |
|---|---|
| **Interval (minutes)** | How often the eyecare overlay appears (default 20) |
| **Duration (seconds)** | How long each break lasts (default 20) |
| **Locked** | Prevent early dismissal |
| **Overlay profile** | Which overlay profile to display |

The eyecare timer starts when the daemon starts and resets automatically
whenever you change the interval setting.

---

## Zikr

**Sidebar → Zikr**

Create named overlay profiles for structured dhikr (remembrance) sessions.
Each Zikr profile can be scheduled to appear at a fixed time or on a
recurring cron schedule.

**Creating a profile:**
1. Click **New** and enter a name
2. Choose a schedule type:
   - **Manual** — triggered only from the GUI or auto-fire chain
   - **Cron schedule** — enter a standard 6-field cron expression
     (e.g. `0 0 7 * * *` for 07:00 every day)
3. Set duration and locked mode
4. Assign widgets (see [Widgets](#widgets))

**Deleting a profile:** select it in the list and click **Delete**.

---

## Reminders

**Sidebar → Reminders**

Similar to Zikr but with an additional trigger type: **On power-on**.
When this trigger is set, the reminder overlay appears automatically
whenever your computer wakes from suspend.

Use Reminders for:
- Morning du'a prompts on laptop open
- Daily task checklists
- Any reminder that should appear after a sleep/wake cycle

All other options (cron schedule, duration, locked, widgets) are identical
to [Zikr](#zikr).

---

## Audio

**Sidebar → Audio**

Browse and preview audio files for the adhan and iqamah.

| Control | Description |
|---|---|
| **Folder** | Set the root folder where your audio files are stored |
| **Preview adhan** | Play the currently selected adhan file |
| **Preview iqamah** | Play the currently selected iqamah file |
| **Stop** | Stop any currently playing audio |
| **Volume** | Adjust playback volume (0–100) |

Audio playback uses your system's default ALSA/PulseAudio output device.
If no device is detected (e.g. a headless server), audio is silently
skipped — no errors are shown.

Supported formats: any format supported by `rodio` (MP3, WAV, OGG, FLAC).

---

## Widgets

**Sidebar → Widgets**

Widgets are the building blocks displayed inside overlays. Each widget has
a type, a name, and a JSON configuration.

### Widget types

| Type | What it shows |
|---|---|
| **Eyecare** | Seconds-remaining countdown for an eye break |
| **Jamah** | Prayer name, Jamah time, and countdown |
| **Tasbih** | Dhikr text with a tap-to-count counter and configurable target |
| **Breathing** | Animated breathing circle with phase label (Inhale / Hold / Exhale) |
| **Reminder** | Title and body text (word-wrapped) |
| **Blank** | Transparent spacer — useful for layout padding |

### Managing widgets

- **New** — create a widget by choosing a type; a default configuration is
  generated automatically
- **Edit** — open the JSON config editor to customise text, targets, colours
- **Delete** — remove a widget (this does not affect overlays already shown)
- **Export** — save one or more widgets as a `.mwidget` ZIP file to share
- **Import** — load a `.mwidget` file from another machine

Widgets are assigned to overlay profiles from the [Zikr](#zikr),
[Reminders](#reminders), or [Jamah Times](#jamah-times) pages.

---

## Logs

**Sidebar → Logs**

View a real-time log of what the daemon has been doing.

**Activity tab** — every prayer time that fired, every overlay that was
triggered, every adhan that played. Rows show event type, detail, and UTC timestamp.

**Errors tab** — warnings and errors, with severity level, message, and context.
Useful for diagnosing audio problems, database errors, or IPC issues.

Click **Refresh** to reload both tabs. Click **Export** to save the current
view as a text file.

---

## Backup & Restore

**Sidebar → Backup**

Protect your settings and widget library.

| Button | What it does |
|---|---|
| **Export backup** | Saves a ZIP archive containing the database and all asset files |
| **Import backup** | Restores from a previously exported ZIP |
| **Factory reset** | Clears all settings and returns to defaults — **irreversible** |

Back up before upgrading to a new version. The backup file can be copied
between machines.

---

## The Overlay

The overlay is a fullscreen, always-on-top window that grabs your keyboard
and pointer (similar to a lock screen). It blurs your desktop background
before drawing on top of it.

**How it works:**

1. The daemon broadcasts an `OverlayTrigger` event at the scheduled time
2. `mawaqit-overlay` (which must be running) receives the trigger
3. The overlay fetches the matching profile and its widget list from the daemon
4. Your desktop is screenshotted and blurred
5. The overlay window appears with the configured widgets
6. The overlay exits when dismissed or when its timer expires

**Unlocked overlays** can be dismissed at any time by pressing **Escape**.

**Locked overlays** ignore Escape and close automatically after the configured
duration. This is suitable for mandatory prayer breaks.

---

## Overlay Modes

| Mode | Default behaviour | Typical use |
|---|---|---|
| **Jamah** | Locked, 10 minutes | Congregation prayer reminder |
| **Eyecare** | Locked, 20 seconds | Screen break |
| **Zikr** | Unlocked, 5 minutes | Dhikr session |
| **Reminder** | Unlocked, 1 minute | General reminder |

The duration and locked state can be overridden per profile in the GUI.

---

## Widget Types

Each overlay profile contains a list of widgets displayed in a vertical grid.

### Eyecare widget

Shows a seconds countdown. Configured with `duration_seconds` in its JSON.

```json
{ "duration_seconds": 20 }
```

### Jamah widget

Shows the prayer name, its Jamah time, and a live countdown.

```json
{ "prayer": "Dhuhr", "jamah_time": "13:15" }
```

### Tasbih widget

Tap the widget to increment the counter. Configure the dhikr text and target.

```json
{ "dhikr": "SubhanAllah", "target": 33 }
```

### Breathing widget

Animated circle that guides inhale / hold / exhale cycles.

```json
{ "inhale_seconds": 4, "hold_seconds": 4, "exhale_seconds": 4 }
```

### Reminder widget

Displays a title and multi-line body text.

```json
{ "title": "Morning Athkar", "body": "Recite Ayat al-Kursi..." }
```

### Blank widget

No visible content. Takes up space in the grid.

```json
{}
```

---

## Auto-Fire Chains

Overlays can be chained: when one ends, the next starts automatically.

**Example chain:** `Eyecare → Jamah`

When the Eyecare overlay finishes, the Jamah overlay starts without any
user action.

**How to configure:**

1. Open the page for the first profile (e.g. Eyecare)
2. Under **Auto-fire chain**, add the profile ID of the next overlay
3. Multiple entries are triggered in the order they appear

Chains are stored in the `schedules` table as `trigger_type = 'autofire'`
with `trigger_value` set to the preceding profile's ID. The daemon processes
them in `created_at` order.

---

## Running as a System Service

The recommended way to run the daemon is as a systemd user unit so it starts
automatically when you log in.

### Install and enable

```bash
mkdir -p ~/.config/systemd/user
cp /path/to/mawaqit/init/mawaqit-daemon.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now mawaqit-daemon
```

### Check status

```bash
systemctl --user status mawaqit-daemon
```

### View live logs

```bash
journalctl --user -u mawaqit-daemon -f
```

### Stop / restart

```bash
systemctl --user restart mawaqit-daemon
systemctl --user stop mawaqit-daemon
```

### Auto-start the overlay and GUI with i3

Add these lines to your `~/.config/i3/config`:

```
exec --no-startup-id mawaqit-overlay
exec --no-startup-id mawaqit-gui
```

Or start the overlay only and launch the GUI on demand with a keybind:

```
bindsym $mod+p exec mawaqit-gui
exec --no-startup-id mawaqit-overlay
```

---

## Troubleshooting

### The GUI shows "not connected"

The daemon is not running. Start it:

```bash
systemctl --user start mawaqit-daemon
# or manually:
mawaqit-daemon
```

Check for errors:

```bash
journalctl --user -u mawaqit-daemon -n 50
```

### Prayer times look wrong

1. Verify your **latitude and longitude** in Prayer Settings
2. Check you have selected the correct **calculation method** for your region
3. If the Hijri date is off by a day, adjust **Hijri adjustment** by ±1

### No adhan sound

1. Check that the audio file path is correct (Prayer Settings → Muezzin)
2. Verify your system audio device is working: `aplay -l`
3. Check the Errors tab in the Logs page for audio-related messages
4. Ensure PulseAudio or PipeWire is running: `pactl info`

### The overlay does not appear

1. Confirm `mawaqit-overlay` is running (it must be started before a trigger fires)
2. Check that a Jamah time or schedule is configured for the expected trigger
3. Look at the Activity log to confirm the daemon fired the event
4. If running in a Wayland session, the overlay requires XWayland

### The overlay appears but I cannot dismiss it

If the overlay is in **locked** mode it will not respond to Escape.
It will close automatically when its configured duration expires.
To change this, edit the profile in the GUI and uncheck **Locked**.

### Database errors on startup

The database is stored at:

```
$XDG_DATA_HOME/mawaqit/mawaqit.db
# (usually ~/.local/share/mawaqit/mawaqit.db)
```

If the database is corrupted, stop the daemon, delete the file, and restart.
The daemon will create a fresh database with default settings. Restore from
a backup if you have one.

### How to reset everything

```bash
systemctl --user stop mawaqit-daemon
rm -rf ~/.local/share/mawaqit/
systemctl --user start mawaqit-daemon
```

This deletes all settings, prayer configs, widgets, and logs.

---

## Data locations

| File | Purpose |
|---|---|
| `~/.local/share/mawaqit/mawaqit.db` | Main SQLite database |
| `$XDG_RUNTIME_DIR/mawaqit.sock` | IPC Unix socket (temporary) |
| `~/.config/systemd/user/mawaqit-daemon.service` | systemd unit file |
