# Horizon

> **Achromatic Optical Liquid Glass** desktop suite for Windows 11 — built with **Rust**, **Tauri v2**, **React**, **Tailwind CSS**, and **Framer Motion**.

**Horizon** pairs two lightweight native Windows HUDs designed to work together seamlessly at the top and bottom edges of your screen:

| App | Role | Highlights |
| --- | --- | --- |
| **Zenith** (`zenith/`) | Top floating Dynamic Island HUD | Clock & Calendar (`.ics`), Media + Synced Lyrics, Discord Voice RPC, Windows Notification Banner & History (`wpndatabase.db`), Weather & System Stats, Antigravity (`agy`) AI chat |
| **Harbor** (`harbor/`) | Bottom floating Dock & Launcher | Native taskbar replacement, HD icon extraction, fuzzy + frecency Launcher, inline calculator & `agy` quick chat, Run as Admin, per-app WASAPI Audio Mixer & output/input switcher, Phone Link companion card, auto-restart watchdog |

---

## Features

### Zenith — Top Island HUD
- **Dynamic Morphing Pill:** expands smoothly with spring physics into a 5-page horizontal carousel (*Clock & Calendar*, *Music & Synced Lyrics*, *Antigravity Chat*, *System & Weather*, *Notification History*).
- **Real Windows Notification History:** reads Windows' native `wpndatabase.db` with timestamps, sender avatars, app filters, unread badge, and click-to-focus app launching.
- **Smart Maximized & Fullscreen Auto-Hide:** glides cleanly off the top edge over maximized windows (with effortless top-center hover peek) and hides completely during fullscreen games/videos.
- **Discord Voice & Bluetooth HUD:** live participant avatars, mute/deafen controls, and Bluetooth peripheral battery chips.

### Harbor — Bottom Dock & Launcher
- **Floating Optical Glass Dock:** safely hides the native Windows taskbar (with automatic work-area reclamation and emergency restore on exit, panic, or system tray).
- **Fluid Continuity:** single-vessel liquid glass morphing between *Launcher*, *Audio Mixer*, and *Settings*, liquid hover popovers, and a shared magnetic hover halo.
- **Power Launcher:**
  - Pre-indexed in Rust (MSIX/Store apps, localized Start Menu `.lnk` shortcuts, and Steam/Epic `.url` games — zero duplicates).
  - Accent-insensitive fuzzy matching + **Frecency** ranking + deduplicated open-window switching.
  - Inline safe math calculator (`145 * 1.21`), direct URL opening, and inline **Antigravity (`agy`)** quick chat (`?question` / `agy question`).
  - **Run as Administrator** (`Ctrl+Shift+Enter`, row Shield button, or right-click menu) and **Open File Location** (`Ctrl+O`).
- **Native Audio Mixer:** per-app WASAPI volume/mute plus instant Output & Input audio device switching (`IPolicyConfig`).
- **Phone Link Companion:** displays phone status, minimalist optical battery cell, and 1-click Screen Mirroring / Messages / Calls / Photos deep links.
- **Self-Watchdog & Single Instance:** automatically relaunches Harbor if it terminates unexpectedly (with crash-loop protection that restores the Windows taskbar) while respecting intentional tray exit.

---

## Tech Stack & Optimizations
- **Backend:** Rust + Tauri v2 + `windows` (Win32 / COM / WASAPI / DWM / Shell).
- **Frontend:** React 19, TypeScript, Tailwind CSS v4, Framer Motion.
- **Low Footprint:** WebView2 `COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW`, trimmed Chromium browser args (`--max-old-space-size=64`), adaptive idle timers, and hidden-layer GPU detachment.

---

## Requirements
- **Windows 11** (64-bit) with Edge WebView2 Runtime (preinstalled on Windows 11).
- For building from source: [Node.js 20+](https://nodejs.org/), [Rust toolchain](https://rustup.rs/), and MSVC Build Tools.

---

## Build & Install (Windows)

```powershell
# 1. Build & create NSIS installer for Zenith
cd zenith
npm install
npx tauri build --bundles nsis

# 2. Build & create NSIS installer for Harbor
cd ..\harbor
npm install
npx tauri build --bundles nsis
```

Installers are generated in:
- `zenith\src-tauri\target\release\bundle\nsis\Zenith_1.0.0_x64-setup.exe`
- `harbor\src-tauri\target\release\bundle\nsis\Harbor_1.0.0_x64-setup.exe`

> **Note:** Unsigned Windows binaries may trigger a SmartScreen prompt on first launch (*More info → Run anyway*).

---

## Optional: Legacy `Win` Key Fallback (`Scancode Map`)

Out of the box, Harbor intercepts the `Win` key natively via a low-level keyboard hook (`WH_KEYBOARD_LL`) **without touching the Windows registry**, keeping all native shortcuts intact (`Win+Shift+S`, `Win+D`, `Win+E`, `Win+L`, `Win+Tab`, etc.).

Only if strict anti-keylogger software blocks user-mode hooks, Harbor includes two optional legacy fallback scripts in `harbor/scripts/`:

- `activar-tecla-win.bat`: maps **Left Win → F23** via Windows' kernel `Scancode Map` registry key (requires Administrator privileges and a reboot). **Trade-off:** disables all `Left Win + <key>` system shortcuts. If you later run `install-horizon.ps1`, pass `-KeepScancodeMap` so the installer does not remove this mapping automatically.
- `restaurar-tecla-win.bat`: deletes the `Scancode Map` entry and restores the original Windows `Win` key after a reboot.

---

## License

Released under the [MIT License](LICENSE).
