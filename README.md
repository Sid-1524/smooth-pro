## About this fork and acknowledgements

This is Sid-1524's integration of [Smooth Pro](https://github.com/MMETehrani/smooth-pro) and the newer [Smooth Desktop](https://github.com/laroping/smooth-desktop), based on the original [Smooth](https://github.com/fursonek/smooth). Thank you to their authors, contributors and the [WinRust](https://github.com/laroping/winrust) contributors whose components are included. See `LICENSE`, `licenses/winrust/` and the component license files for license terms. This project is distributed under GPL-3.0-only.

Updates for this fork are published at [Sid-1524/smooth-pro releases](https://github.com/Sid-1524/smooth-pro/releases). The updater checks the release version and verifies the GitHub-provided SHA-256 digest before installing an update. The repository includes a release workflow for matching `vX.Y.Z` tags; GitHub Actions must be enabled for the fork before relying on automated publishing.

<p align="center"><img src="docs/images/banner.webp" width="100%" alt="Smooth Pro floating glass bar over three wallpapers"></p>

<h1 align="center">Smooth Pro</h1>

> This fork integrates Smooth Pro `523f9ce` with Smooth Desktop `e3cefb2` (1.0.5). It keeps the Smooth profile in `%LOCALAPPDATA%\Smooth` and checks this fork for updates.

<p align="center">
  <b>The fast-moving, feature-packed community fork of <a href="https://github.com/fursonek/smooth">Smooth</a> for Windows 11.</b><br>
  An integration of Smooth Pro and Smooth Desktop with configurable touchpad gestures, a two-workspace overview, and notification banners in the main pill.
</p>

<p align="center">
  <a href="https://github.com/Sid-1524/smooth-pro/releases/latest">
    <img src="https://img.shields.io/github/v/release/Sid-1524/smooth-pro?style=for-the-badge&color=4f8ef7&label=Download%20Smooth%20Pro" alt="Download latest Smooth Pro release">
  </a>
  <a href="https://github.com/fursonek/smooth">
    <img src="https://img.shields.io/badge/Tracks%20Upstream-Smooth%20v0.6.0-2ea043?style=for-the-badge" alt="Tracks Upstream Smooth v0.6.0">
  </a>
  <a href="https://github.com/Sid-1524/smooth-pro/pulls">
    <img src="https://img.shields.io/badge/PRs-Welcome%20%26%20Fast%20Merge-a371f7?style=for-the-badge" alt="PRs Welcome and Fast Merge">
  </a>
</p>

<p align="center">
  <img src="docs/images/pro/bar-pro.png" width="100%" alt="Smooth Pro floating bar showing GitHub, CPU, Memory, Status with keyboard language, Bluetooth headphone battery ring, Jalali date, OTP pill, Apps, dedicated Notifications island, AI limits, Disk and Show Desktop">
  <br><sub><b>Smooth Pro Bar (v0.6.0-pro.1)</b> — Bluetooth battery ring, Jalali/Dual date, keyboard language badge, dedicated Notifications island, AI limits &amp; Show Desktop</sub>
</p>

---

## Why Smooth Pro?

This fork adds configurable three- and four-finger touchpad swipes for switching Smooth desktops, opening the desktop overview, and switching windows. See [Touchpad gestures](#touchpad-gestures) for the defaults and setup.

We love [fursonek/smooth](https://github.com/fursonek/smooth) — its single native Rust binary, GPU-driven Windows Composition animations, near-zero idle CPU, and crash-safe taskbar guard process are unmatched.

This fork combines a snapshot of Smooth Pro with Smooth Desktop 1.0.5 and includes the changes listed below. It does not automatically incorporate every later upstream release:

- **Upstream sources:** Based on Smooth Pro `523f9ce` and Smooth Desktop `e3cefb2`; later changes must be reviewed and integrated separately.
- **Inherited features:** The integration retains code for features including the notifications island, Phone Link companion, Google Calendar &amp; Tasks, Start folders, Dock magnification, and clipboard categories. They have not all been individually verified in this fork.
- **Drop-In Compatible:** Uses the same `%LOCALAPPDATA%\Smooth` config directory and keeps `smooth --try` (runs safely beside the Windows taskbar) and the crash-safe guard process intact.
- **Contributions:** Changes can be proposed through this fork’s pull requests.

The first two columns reproduce Smooth Pro’s historical comparison for those releases. The third describes this fork; inherited features have not all been individually verified here.

| Capability | Upstream Smooth (`v0.6.0`) | Smooth Pro (`v0.6.0-pro.1`) | **This fork (`v1.0.8`)** |
|---|:---:|:---:|---|
| Native Rust binary, GPU Composition, guard process, 16 languages | ✅ | ✅ | Not individually verified |
| **Complete Persian (`فارسی`) localization** | — | ✅ | Not individually verified |
| **Dedicated Notifications island** (`Win+N`, inline images, live toast expansion, auto-hide Windows toast banners) | — | ✅ | Not individually verified |
| **Floating Phone Link companion panel** beside Start (staggered spring reveal) | — | ✅ | Not individually verified |
| **Start folders** (buttonless drag-to-group, inline rename, morphing popups) &amp; **App Library (`Tab`)** | — | ✅ | Not individually verified |
| **Google Calendar &amp; Google Tasks** (OAuth 2.0 PKCE + DPAPI, colors, Meet links, Timeline view, reminders) | — | ✅ | Not individually verified |
| **Jalali (Persian) &amp; Dual calendar** + **Smart Live Calendar Pill** with countdown | — | ✅ | Not individually verified |
| **True Apple cosine-bell Dock magnification** + **Desktop expand** + **Recent unpinned apps** | — | ✅ | Not individually verified |
| **Reactive Recycle Bin** (drag-and-drop to trash + live Explorer gulp animation) &amp; **Downloads** button | — | ✅ | Not individually verified |
| **Bluetooth headphone battery ring** right on the Status island | — | ✅ | Not individually verified |
| **Brightness Pill** (matches Volume Pill) + **Keyboard language badge** (`Win+Space` / `Alt+Shift`) | — | ✅ | Not individually verified |
| **Clipboard (`Win+V`) custom categories &amp; notes** (searchable, backward-compatible) | — | ✅ | Not individually verified |
| **Network widget with persistent Today &amp; Last 24h traffic** | — | ✅ | Not individually verified |
| **Antigravity CLI** quota limits (alongside Claude, Codex, T3 Code) + **Hibernate** in Power menu | — | ✅ | Not individually verified |
| Configurable three- and four-finger touchpad swipes | Not assessed | Not assessed | Implemented; physical device testing pending |
| Three-finger desktop overview with previews and drag-to-move | Not assessed | Not assessed | Implemented for two Smooth-managed workspaces |
| Dismiss overview by swipe down, Escape, close button or click outside | Not assessed | Not assessed | Implemented; physical device testing pending |
| Notification banners in main pill, opening notifications pill | Not assessed | Not assessed | Implemented; live delivery not yet verified |
| Updates from this fork’s GitHub releases | Not assessed | Not assessed | Implemented; automatic release workflow not yet verified |

---

## Visual Feature Showcase

### 1. Start Menu, Morphing Folders, App Library &amp; Phone Link Companion
- **Live GPU spring reordering** for pinned apps, folders, and folder popups — icons glide smoothly across rows and columns on Windows Composition instead of snapping.
- **Buttonless Windows 11 folder gestures:** drag an app onto the **center** of another app to create a folder with live preview, drag to the **side edges** to reorder, click a folder's title to **rename inline**, and drag the last app out to auto-dissolve the folder.
- **Auto-categorized App Library (`Tab`):** iOS/VisionOS-style borderless frosted glass pods with automatic app classification, per-app category overrides, hidden-category toggles, configurable grid columns (`6–10`), popup columns (`3–6`), icon sizes, Most Used shelf, and JSON layout import.
- **Floating Phone Link companion panel beside Start:** slides smoothly out from behind Start after Start's spring settles, with collapsible phone toggle, connected device battery &amp; Bluetooth status, quick actions (*Messages, Calls, Photos, Send files, Phone screen*), and recent activity — zero background polling.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/images/pro/start-phone.png" alt="Minimal borderless Start menu with floating Phone Link companion panel" width="100%">
      <br><sub><b>Start Menu + Floating Phone Link Companion</b> — folders, borderless pills &amp; live phone card</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/images/pro/start-library.png" alt="Auto-categorized App Library glass pods" width="100%">
      <br><sub><b>App Library (Tab)</b> — auto-categorized frosted glass pods</sub>
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/images/pro/folder-pop.png" alt="Morphing folder popup with inline rename" width="50%">
  <br><sub><b>Morphing Folder Popup</b> — click the title to rename live, drag apps in or out</sub>
</p>

---

### 2. Dedicated Notifications Island (`Win+N`) &amp; Native Banner Suppression
- **Standalone glass island on the bar:** displays up to 3 overlapping sender app avatars + unread count badge when notifications are waiting, and collapses to a sleek bell icon when empty.
- **In-place live toast expansion:** incoming toasts expand smoothly right inside the Notifications island instead of covering your music, timer, or calendar in the Pill — while **automatically hiding duplicate Windows 11 native toast banners** (`EVENT_OBJECT_SHOW` hook, zero idle CPU, zero registry edits).
- **Full-height rich panel (`Win+N`):** renders attached notification images (screenshots, hero banners) directly inline with rounded corners, top-aligned timestamps, one-click **Mark as read (`✓`)**, and click-to-expand actions (`Open`, native Windows toast action buttons like `Reply`, and `Copy`).

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/images/pro/notifications-island-collapsed.png" alt="Collapsed Notifications island on the bar with stacked sender avatars and unread badge" width="100%">
      <br><sub><b>Bar Island (Collapsed)</b> — stacked sender avatars &amp; unread counter</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/images/pro/notifs-toast.png" alt="Live toast expanding directly on the Notifications island" width="100%">
      <br><sub><b>Live Toast Expansion</b> — expands in place without hijacking the Pill</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/images/pro/notifications-bar.png" alt="Full-height live Notifications panel on Windows 11 desktop" width="88%">
      <br><sub><b>Live Full-Height Panel (Win+N)</b> — inline screenshots, hero images &amp; <code>✓</code> mark-as-read</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/images/pro/notifications.png" alt="Expanded notification card with Open, Reply, and Copy actions" width="90%">
      <br><sub><b>Click-to-Expand Actions</b> — Open, native XML action buttons &amp; Copy</sub>
    </td>
  </tr>
</table>

---

### 3. Google Calendar &amp; Tasks, Jalali / Dual Calendar &amp; Smart Live Pill
- **Google Calendar &amp; Google Tasks (OAuth 2.0 PKCE + Windows DPAPI):** connect your own Desktop OAuth Client ID (zero embedded secrets, encrypted refresh token on disk), view color-coded events in a spacious **Calendar tab** or hourly **Timeline view**, get **10-minute event reminders**, join Google Meet / Zoom / Teams in one click, and manage Google Tasks with expandable cards and a collapsible *Completed* section.
- **Jalali (Persian) &amp; Dual Calendar:** choose **Jalali**, **Dual (Jalali + Gregorian)**, or **Gregorian** in *Settings → General* with Persian month/weekday names and Saturday-first weeks, cleanly layered over internal Gregorian dates.
- **Smart Live Calendar Pill:** automatically highlights your active meeting → next upcoming event with live countdown (`in 3h 43m`) → all-day event → greeting, paired with a crisp live day-number calendar badge.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/images/pro/calendar-dual.png" alt="Dual Jalali and Gregorian calendar with event details and Google Meet link" width="100%">
      <br><sub><b>Dual Jalali / Gregorian Calendar</b> — color-coded events &amp; one-click meeting join</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/images/pro/todo.png" alt="Google Tasks and local To-do with expandable cards and Completed section" width="100%">
      <br><sub><b>Google Tasks &amp; To-do</b> — expandable cards, due dates &amp; collapsible Completed list</sub>
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/images/pro/pill-event.png" alt="Smart Pill with live calendar day badge and upcoming event countdown" width="46%">
  <br><sub><b>Smart Live Calendar Pill</b> — crisp live day badge &amp; real-time countdown</sub>
</p>

---

### 4. macOS Dock Physics, Reactive Recycle Bin, Network Traffic &amp; AI Limits
- **True Apple cosine-bell Dock magnification:** smooth raised-cosine wave across 5–7 neighboring icons with zero overlap, synchronized dock expansion, continuous magnification strength slider (`1.15x–2.00x`), and optional **Expand on desktop** when all windows are minimized.
- **Reactive Recycle Bin &amp; Downloads:** native empty/full Windows Recycle Bin icon on the Apps island supporting **drag-and-drop to trash** (`FOF_ALLOWUNDO`, so `Ctrl+Z` still works), spring gulp/bounce animation on drop **and** whenever files are deleted anywhere in File Explorer, plus right-click *Open / Empty Recycle Bin* and an optional **Downloads** shortcut.
- **Recent unpinned apps:** optionally suggests up to 3 recently used unpinned apps at the end of the Apps dock (macOS style).
- **Bluetooth headphone battery ring:** shows a live circular battery ring around a headphone icon right on the Status island whenever a Bluetooth audio device reports battery, with low-charge warning color and click-through to Bluetooth settings.
- **Compact Network widget:** live speed graph plus persistent **Today** and **Last 24h** download/upload totals and active link speed.
- **Brightness Pill &amp; AI Limits:** smooth hardware Brightness Pill matching the Volume Pill, plus **Antigravity CLI** quota tracking alongside Claude app/Code, Codex, and T3 Code.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/images/pro/network.png" alt="Compact Network widget showing live graph, link speed, Today and Last 24h traffic" width="90%">
      <br><sub><b>Network Panel</b> — live graph, link speed, Today &amp; Last 24h totals</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/images/pro/ai-limits.png" alt="AI limits panel showing session and weekly usage pace" width="90%">
      <br><sub><b>AI Plan Limits</b> — Antigravity, Claude, Codex, T3 Code &amp; custom sources</sub>
    </td>
  </tr>
</table>

---

### 5. Clipboard Categories &amp; Notes (`Win+V`) &amp; Enhanced `Alt+Tab`
- **Clipboard categories &amp; notes:** create and manage custom categories, attach notes to any clip right inside `Win+V`, filter by category alongside `All / Pictures / Texts / Files` and pins, and search across text, categories, and notes (100% backward-compatible with existing `stash.json`).
- **Enhanced `Alt+Tab` &amp; Desktop:** live window previews (including minimized windows), `×` close button &amp; `Delete` key, centered short last row, Aero Peek on hover, **Hibernate** in Power menu, and `Ctrl+Win+V` Sound Mixer.

<table>
  <tr>
    <td align="center" width="52%">
      <img src="docs/images/pro/clipboard.png" alt="Clipboard manager with custom categories, notes, and instant search" width="100%">
      <br><sub><b>Clipboard (Win+V)</b> — custom categories, per-item notes &amp; instant search</sub>
    </td>
    <td align="center" width="48%">
      <img src="docs/images/pro/switcher.png" alt="Alt+Tab window switcher with close buttons and centered last row" width="100%">
      <br><sub><b>Alt+Tab Switcher</b> — live previews, close buttons &amp; centered last row</sub>
    </td>
  </tr>
</table>

---

### 6. Complete Persian (`فارسی`) + 16 Languages
Smooth Pro includes all 16 upstream languages (`English`, `Čeština`, `Deutsch`, `Español`, `Français`, `Italiano`, `Magyar`, `Polski`, `Português`, `Tiếng Việt`, `Türkçe`, `Русский`, `日本語`, `简体中文`, `繁體中文`, `한국어`) **plus complete Persian (`فارسی`)** localization covering the bar, Home, Start, Quick Settings, Clipboard, Alt+Tab, Notifications, and every Settings page.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/images/pro/persian-home.png" alt="Persian Home panel" width="100%">
      <br><sub><b>Persian Home Panel (فارسی)</b> — native Persian UI &amp; Jalali calendar</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/images/pro/persian-settings.png" alt="Persian Settings panel" width="100%">
      <br><sub><b>Persian Settings (تنظیمات)</b> — every setting localized cleanly</sub>
    </td>
  </tr>
</table>

---

## Contributing &amp; Pull Requests — Fast Reviews &amp; Merges!

**Pull requests are wide open and reviewed fast.**

Upstream Smooth moves cautiously by design, which leaves dozens of great community ideas waiting in the queue. **Smooth Pro's mission is to be the active, community-powered edition** that moves quickly while keeping Smooth's rock-solid Rust core and parallel compatibility with upstream releases.

If you have a feature, UI polish, language, or bugfix you want to see shipped:
1. Fork [`Sid-1524/smooth-pro`](https://github.com/Sid-1524/smooth-pro) and branch off `main`.
2. Respect Smooth's core principles:
   - Keep pure, testable logic in `smooth-core` with unit tests.
   - Zero idle CPU when nothing is happening, and avoid unnecessary crate dependencies.
   - Don't weaken the taskbar restore / guard process safety net.
   - Always test safely with `smooth-desktop.exe --try`.
3. Run `cargo fmt --all`, `cargo test --workspace`, and `cargo clippy --workspace --all-targets`.
4. Open a PR (screenshots or `smooth --render` previews are always appreciated!) — we aim to review, polish, and merge quickly so everyone can enjoy it in the next `-pro` release.

---

## Download &amp; Installation

### Option 1: Grab the prebuilt binary (Recommended)
Download `smooth-desktop.exe` from the [**latest release of this fork**](https://github.com/Sid-1524/smooth-pro/releases/latest) for Windows 11:

```powershell
smooth-desktop.exe --try        # Try safely beside the Windows taskbar (no keys taken)
smooth-desktop.exe              # Run Smooth Pro
smooth-desktop.exe --install    # Install to your programs with a Start shortcut
```

### Option 2: Build from source
Requires [Rust](https://rustup.rs) and Visual Studio C++ build tools:

```powershell
git clone https://github.com/Sid-1524/smooth-pro.git
cd smooth-pro
cargo build --release -p smooth-shell
```

The single binary will be at `target\release\smooth-desktop.exe`.

- `--quit` exits cleanly; `--restore` immediately restores the Windows taskbar if ever needed; `--uninstall` removes it completely.
- All settings, folders, clipboard items, and data live in `%LOCALAPPDATA%\Smooth` (`config.toml` can be edited by hand) and are compatible with upstream Smooth.
- **Versioning:** this fork publishes its own `vX.Y.Z` releases.

---

## Touchpad gestures

In standalone shell mode, Smooth can handle three- and four-finger swipes on a precision touchpad. The defaults are:

| Gesture | Action |
|---|---|
| Three fingers left or right | Switch between Smooth desktops |
| Three fingers up | Open the desktop overview |
| Three fingers down | Show the desktop |
| Four fingers left or right | Switch windows; lift your fingers to select |
| Four fingers up | Open the window switcher |
| Four fingers down | Show the desktop |

The desktop overview displays Smooth's two workspaces and the windows on the current workspace. Dismiss it with a three-finger swipe down, Escape, its close button, or a click outside. Drag a window card onto another desktop preview to move it there. Desktop previews use small in-memory snapshots taken when a workspace is visited; an uncaptured workspace shows the wallpaper until a snapshot is available. These are Smooth-managed workspaces, with a current limit of two; they are not Windows virtual desktops.

To change the actions, open **Smooth Settings → Shortcuts** and turn on **Touchpad swipe gestures**. The horizontal swipe, swipe up, and swipe down actions can be configured separately for three and four fingers. In **Windows Settings → Bluetooth & devices → Touchpad**, set the Windows three- and four-finger **Swipes** actions to **Nothing** to prevent Windows and Smooth from responding to the same gesture. The tap settings are separate; choose **Middle mouse button** for three-finger taps if desired.

Gesture recognition depends on touchpad and Windows support, and Smooth's swipe handling is intended for standalone shell mode. Test the gestures on your own device.

---

## Notification banners

New Windows notifications appear briefly in the main pill when **Settings → Notifications → Show in the pill** is enabled and Do Not Disturb is off. Click a banner to open the notifications pill and view your notifications. Windows must allow Smooth to access notifications.

---

## Keyboard Shortcuts

| Keys | Action |
|---|---|
| <kbd>Win</kbd> / <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Focus or launch app on the bar (with <kbd>Shift</kbd>: new window) |
| <kbd>Win</kbd>+<kbd>A</kbd> | Quick settings |
| <kbd>Win</kbd>+<kbd>N</kbd> | Dedicated Notifications panel |
| <kbd>Win</kbd>+<kbd>V</kbd> | Clipboard with categories &amp; notes (<kbd>Ctrl</kbd>+<kbd>Enter</kbd> copy only, <kbd>Ctrl</kbd>+<kbd>P</kbd> pin, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> filter) |
| <kbd>Ctrl</kbd>+<kbd>Win</kbd>+<kbd>V</kbd> | Per-app sound mixer |
| <kbd>Win</kbd>+<kbd>B</kbd> | Focus notification-area icons in quick settings |
| <kbd>Win</kbd>+<kbd>Space</kbd> / <kbd>Alt</kbd>+<kbd>Shift</kbd> | Switch keyboard language |
| <kbd>Tab</kbd> (in Start) | Switch between *Pinned* and *App Library* |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | Live window switcher (type to filter, <kbd>Delete</kbd> or click `×` to close) |

Each shortcut can be handed back to Windows in *Settings*.

---

## Your Taskbar Always Comes Back

- Your original taskbar state is saved **before** it is hidden.
- A tiny separate guard process monitors Smooth — if Smooth quits, crashes, or is terminated, the guard automatically restores the Windows taskbar.
- No system files are modified, no DLL injection is used, and no administrator privileges are required.
- Emergency fallback: `smooth --restore`.

---

## Privacy

Zero telemetry and zero accounts required. Network calls only happen for features you explicitly turn on:

| Feature | Network destination |
|---|---|
| Weather | [Open-Meteo](https://open-meteo.com) (only if you set a town) |
| GitHub activity | Your public GitHub profile (only if you enter a username) |
| Calendars &amp; Tasks | `.ics` URLs you add, or Google Calendar &amp; Tasks API only if you connect your own OAuth client (tokens encrypted locally via Windows DPAPI) |
| AI plan limits | Local files (`Claude`, `Codex`, `Antigravity`, `T3 Code`) or `https://` URLs you explicitly add |

---

<p align="center">
  Built with ❤️ on top of <a href="https://github.com/fursonek/smooth">fursonek/smooth</a> — star the repo &amp; open a PR!
</p>
