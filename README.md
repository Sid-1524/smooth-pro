# Smooth Meridian

Smooth Meridian is a Windows 11 desktop shell that combines the Smooth bar and panels with a file manager, task manager, desktop, and touchpad controls. This fork integrates [Smooth Pro](https://github.com/MMETehrani/smooth-pro) with [Smooth Desktop](https://github.com/laroping/smooth-desktop), and adds the changes described below.

![Smooth Meridian bar](docs/images/pro/bar-pro.png)

## Get started

Download `smooth-desktop.exe` from the [latest release of this fork](https://github.com/Sid-1524/smooth-meridian/releases/latest). On Windows 11, run it to start Smooth, or use PowerShell:

```powershell
.\smooth-desktop.exe --try      # Try Smooth beside the Windows taskbar
.\smooth-desktop.exe --install  # Install Smooth and add a Start shortcut
.\smooth-desktop.exe --quit     # Close the running bar
.\smooth-desktop.exe --restore  # Restore the Windows taskbar and folder handling
```

Open Smooth's settings to choose which parts of Windows it replaces. Settings and local data are stored under `%LOCALAPPDATA%\Smooth`. The updater checks this fork's GitHub releases and verifies the executable's SHA-256 digest. With automatic updates enabled, it downloads an update and applies it when the computer is idle; updates can also be checked in Settings.

## Bar, Start, and panels

- Arrange the bar's pills and choose their sizes and appearance. The main pill can remain larger while the other pills use the compact size.
- Start includes pinned apps, folders and an app library. The optional Phone Link companion can appear beside Start when a compatible phone is connected.
- The bar includes weather, music, volume, brightness, network activity, memory, clipboard and other configurable panels. In the memory and processor panels, the end-task button ends the listed instances of a program. Calendar and notifications are accessible from their respective panels.
- The app switcher shows window previews and allows windows to be closed. Tab changes the selected window; moving the pointer doesn't, and a click opens the chosen window. Desktop peek shows the desktop while the pointer rests on the desktop control.

Panel availability depends on the selected settings and on the services or devices connected to Windows.
Smooth can handle volume keys during games and show its non-activating volume or brightness pill over a borderless full-screen window. Exclusive Direct3D games can prevent desktop-composed overlays from appearing; Smooth keeps its overlay hidden when Windows reports that mode to avoid interrupting the game.

## Notifications

With **Settings → Notifications → Show in the pill** enabled, new notifications can appear in the main pill. Select a banner to open the notifications panel. Smooth needs Windows notification access, and Do Not Disturb can suppress its banners.

Smooth attempts to suppress duplicate Windows notification banners while its own banners are enabled. Windows, apps, and games may use different notification surfaces, so not every pop-up is necessarily a Windows notification banner. Phone Link transfers can report progress when Windows supplies it.

## Touchpad gestures and desktops

In standalone shell mode, Smooth can handle swipes from a compatible precision touchpad. The default actions are:

- **Three fingers left or right:** switch between Smooth desktops.
- **Three fingers up:** open the desktop overview.
- **Three fingers down:** show the desktop.
- **Four fingers left or right:** switch windows; lift your fingers to select.
- **Four fingers up:** open the window switcher.
- **Four fingers down:** show the desktop.

The overview displays two Smooth-managed workspaces. Drag a window card onto another desktop preview to move it. Previews use in-memory snapshots captured when a workspace is visited, with the wallpaper as a fallback. Dismiss the overview with a three-finger downward swipe, Escape, the close button, or a click outside. These workspaces are separate from Windows virtual desktops.

Change the swipe actions under **Smooth Meridian Settings → Shortcuts → Touchpad swipe gestures**. To avoid both Windows and Smooth Meridian handling the same swipe, set the Windows three- and four-finger **Swipes** actions to **Nothing** under **Windows Settings → Bluetooth & devices → Touchpad**. Tap settings are separate: select **Middle mouse button** for three-finger taps in Windows if desired. Gesture support depends on the touchpad, driver, and Windows configuration.

## File manager and Phone Link

The built-in file manager provides folder navigation, tabs, search, archives, thumbnails, and a right-hand preview/details pane. Press **Alt+P** to show or hide the pane. It previews images, PDF, HTML and common text files, as well as file types supported by installed out-of-process Windows preview handlers; unsupported files show details instead. Folder rows can be opened by double-clicking the row.

A phone exposed through Link to Windows can appear in the navigation sidebar. The file context menu can hand files to the connected phone through Phone Link when Windows provides that action. Phone availability, transfers, and clipboard synchronization depend on Windows, Phone Link, the phone, and their permissions; Smooth does not replace the Phone Link service.

## Other included features

The integration includes the dedicated notifications panel, clipboard categories and notes, configurable dock magnification, a recycle bin and downloads shortcut, and the task manager. It also contains Smooth Pro's Google Calendar and Tasks integration, Jalali and dual-calendar options, and Bluetooth battery indicators. Some features require additional setup or a compatible device.

Useful shortcuts, when enabled in Smooth settings, include **Win+E** for files, **Win+N** for notifications, **Win+V** for clipboard, **Alt+Tab** for the window switcher, and **Ctrl+Shift+Esc** for the task manager. Settings can hand supported shortcuts back to Windows.

## Build from source

Install [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then run:

```powershell
git clone https://github.com/Sid-1524/smooth-meridian.git
cd smooth-pro
cargo test --locked -p smooth-core -p smooth-motion -p smooth-shapes -p winrust-common
cargo build --release --locked -p smooth-shell
```

The executable is `target\release\smooth-desktop.exe`. See [CHANGELOG.md](CHANGELOG.md) for release history. The release workflow expects a `vX.Y.Z` tag matching the workspace version and changelog; GitHub Actions must be enabled for automated publishing.

## Credits and license

This fork builds on [Smooth Pro by MMETehrani](https://github.com/MMETehrani/smooth-pro), [Smooth Desktop by laroping](https://github.com/laroping/smooth-desktop), the original [Smooth by fursonek](https://github.com/fursonek/smooth), and the [WinRust](https://github.com/laroping/winrust) contributors. Thank you to their authors and contributors.

Explorer's Shift+wheel horizontal scrolling was inspired by [DarkionAvey's GPU-accelerated Explorer view](https://github.com/DarkionAvey/windhawk-gpu-accelerated-explorer-view); this project implements the interaction independently and does not include its Windhawk renderer. See [LICENSE](LICENSE), `licenses/winrust/`, `licenses/hull/`, and component license files for applicable terms. This project is distributed under GPL-3.0-only.
