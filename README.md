# RustWA

RustWA is a native desktop client for WhatsApp, written in Rust. It uses
[`eframe`/`egui`](https://github.com/emilk/egui) for the interface and
[`whatsapp-rust`](https://github.com/jlucaso1/whatsapp-rust) for the WhatsApp Web
protocol. It is a single native binary: no Electron, no browser runtime, and no
web view.

It builds and runs on Windows and Linux.

> **Unofficial client.** RustWA is not affiliated with WhatsApp or Meta.
> Unofficial or automated clients may violate WhatsApp's Terms of Service. Use
> it at your own risk, and keep the official app available for important
> accounts.

## Features

- **Native GUI** with a light and dark theme, system fonts, vector icons, and a
  responsive three-pane layout.
- **Real WhatsApp linking**: scan a QR code from WhatsApp on your phone
  (Settings → Linked devices → Link a device).
- **Messaging**: send and receive text messages, sync recent chat history from
  your phone, reconnect to a linked session on the next start, and unlink the
  device.
- **Media and emoji**: photos, stickers, and voice messages are downloaded,
  cached, and shown in the chat; voice notes show their duration and waveform
  and open in the system media player. The emoji picker has a large set of
  emoji, with a bundled monochrome emoji font so modern emoji render instead of
  empty boxes.
- **Delivery and read status**: sent messages show clock (pending), one tick
  (sent), two ticks (delivered), and blue ticks (read). Delivery and read
  receipts from other devices update messages live, and opening a chat sends
  read receipts.
- **Contacts and profile pictures**: saved address-book names are applied to
  direct chats and group sender labels, push names fill in unsaved contacts,
  and profile pictures are downloaded once and cached locally.
- **Local storage**: chats, messages, contacts, settings, cached profile
  pictures, and the WhatsApp session are stored on your computer. Messages and
  chats are stored in SQLite and messages are loaded lazily per chat.
- **Demo mode**: six local sample chats with simulated replies. Demo mode never
  connects to WhatsApp and is clearly labelled as local-only.
- **Chat tools**: search chats and messages, filter all/group chats, pin,
  archive, mark read or unread, drafts, emoji picker, and copy message text.
- **History sync without freezing**: large history batches are processed in
  small chunks per frame so the window stays responsive during pairing.
- **New chat**: start a one-to-one chat by phone number in live mode, or create
  a local chat in demo mode.
- **Languages**: English, Italian, French, German, and Russian. Pick the
  language in **Settings → Language**.
- **App lock and locked chats**: set a password in **Settings → App lock** to
  lock RustWA at start. Chats you lock from their menu stay hidden until you
  unlock the locked chats with the password.
- **Pinned messages**: pin or unpin a message from its menu and see the pinned
  message banner at the top of the chat. Call log entries use phone and video
  symbols, and the chat header uses phone and video icons.
- **Calls**: voice and video calls with microphone and camera support.
- **Auto-update**: RustWA checks GitHub Releases at start, downloads the new
  version for Windows and installs it on restart, and shows an announcement
  banner after an update. On Linux it downloads the new `.deb` package and
  shows the install command.
- **Background network runtime**: WhatsApp networking runs on a separate Tokio
  thread so the interface stays responsive.

## Screenshots

![RustWA demo chat](screenshots/demo.png)

![RustWA chat conversation](screenshots/chat.png)

## Requirements

- Rust 1.95 or newer. Install it with [rustup](https://rustup.rs/).
- **Windows 10/11**: either the MSVC toolchain (with Visual Studio Build Tools)
  or the GNU toolchain (`x86_64-pc-windows-gnu`). The GNU build was used for the
  Windows binary tested here.
- **Linux**: an X11 or Wayland desktop session with OpenGL, plus build tools.

  Debian/Ubuntu:

  ```bash
  sudo apt install build-essential pkg-config libx11-dev libxkbcommon-dev \
      libxkbcommon-x11-dev libwayland-dev libgl1-mesa-dev libasound2-dev \
      libclang-dev clang nasm
  ```

  Fedora:

  ```bash
  sudo dnf install gcc pkgconf-pkg-config libX11-devel libxkbcommon-devel \
      wayland-devel mesa-libGL-devel
  ```

  At runtime the binary needs the usual desktop libraries, for example
  `libgl1`, `libx11-6`, `libxkbcommon0`, and `libwayland-client0` on
  Debian/Ubuntu.

## Install the .deb package (Debian, Ubuntu)

Prebuilt packages are on the [Releases page](https://github.com/marcofasi164-ops/rustwa/releases):

```bash
wget https://github.com/marcofasi164-ops/rustwa/releases/latest/download/rustwa_0.2.0_amd64.deb
sudo apt install ./rustwa_0.2.0_amd64.deb
rustwa
```

`apt` installs the required libraries. You can also start **RustWA** from your
application menu. The package is for x86_64 Linux with glibc 2.35 or newer
(Ubuntu 22.04+, Debian 12+).

## Build and run

```bash
cargo build --release
```

Build the `.deb` from a Linux release binary:

```bash
rustc -O --edition 2021 packaging/build_deb.rs -o target/build_deb
target/build_deb --binary target/release/rustwa
# output: dist/rustwa_0.2.0_amd64.deb
```

The binary is written to:

- Windows: `target\release\rustwa.exe`
- Linux: `target/release/rustwa`

Run it:

```bash
# Windows (PowerShell or cmd)
.\target\release\rustwa.exe

# Linux
./target/release/rustwa
```

For development:

```bash
cargo run -- --demo
cargo test
```

## Command line options

| Option | Effect |
| --- | --- |
| `--demo` | Open the local demo immediately. |
| `--link` | Start the QR linking screen immediately. |
| `--dark` | Start with the dark theme. |
| `--data-dir <PATH>` | Store chats, settings, and session data in `PATH`. |
| `-h`, `--help` | Show help. |

The environment variable `RUSTWA_DATA_DIR` does the same as `--data-dir`.

## Data location

By default RustWA uses the operating system's application data folder for
RustWA. The exact path is shown in **Settings → Storage**. You can override it
with `--data-dir` or `RUSTWA_DATA_DIR`.

| File | Contents |
| --- | --- |
| `chats.db` | Real chats, messages, and link state. |
| `demo.db` | Demo chats and messages. |
| `settings.db` | App settings such as the theme. |
| `avatars/` | Cached profile pictures used by the chat list and chat header. |
| `media/` | Downloaded photos, stickers, and voice messages. |
| `whatsapp-session.db` | WhatsApp protocol session and credentials. |

Keep the data folder private. Unlinking logs the device out and returns to the
welcome screen; locally stored chat history stays on the computer.

## How linking works

1. Start RustWA and choose **Link a device** (or run `rustwa --link`).
2. On your phone, open WhatsApp → **Settings** → **Linked devices** →
   **Link a device**.
3. Scan the QR code shown in RustWA. The code refreshes automatically before it
   expires.
4. After pairing, recent chats sync from your phone and new messages arrive in
   the chat list. Contact names, group sender labels, and profile pictures are
   loaded automatically; the chat list shows a syncing status while history
   arrives.

## Limitations

- Meta AI and Muse AI are not included: they are not part of the WhatsApp Web
  protocol used by the linked-device library.
- The app lock protects the interface with a local password and hides locked
  chats in the UI. It does not encrypt the SQLite files on disk.
- Photos, stickers, and voice messages can be received and viewed. Sending
  media is not supported. Video and document messages are shown as labels with
  their caption or file name, without downloading the file. Voice notes open in
  the system media player instead of playing inside the app.
- Media already stored as placeholders by older versions is filled in only when
  WhatsApp sends that message again in a new history sync (unlink and link the
  device again to trigger it). New incoming media works immediately.
- No calls (voice or video), group management, status updates, reactions,
  replies, editing, deletion, or desktop notifications.
- History sync depends on what WhatsApp sends to a linked device; it may not
  include your full chat history, and a chat stays with a phone number as its
  title when the contact is not in your address book and has no push name.
- Profile pictures are snapshots: changes made on your phone are picked up when
  WhatsApp sends a picture-update event, and removed pictures fall back to
  initials.
- The upstream `whatsapp-rust` library primarily targets Linux. RustWA compiles
  and runs on Windows (the QR pairing screen was tested there), but Windows is
  not officially qualified upstream.
- On the Windows machine used to prepare this project, the Linux target passed
  `cargo check` with Zig as the C cross-compiler, but the Linux GUI was not run
  or runtime-tested. The included GitHub Actions workflow builds and tests both
  Windows and Linux.

## Project layout

| Path | Purpose |
| --- | --- |
| `src/main.rs` | Entry point, command line parsing, window setup. |
| `src/app.rs` | App state, modes, backend events, persistence, sending. |
| `src/app/ui.rs` | Theme helpers, icons, onboarding, dialogs, QR drawing. |
| `src/app/main_ui.rs` | Rail, chat list, chat view, bubbles, composer. |
| `src/backend.rs` | Background Tokio runtime and WhatsApp client callbacks. |
| `src/store.rs` | SQLite schema and queries. |
| `src/model.rs` | Shared data types and formatting helpers. |
| `src/i18n.rs` | Interface translations (English, Italian, French, German, Russian). |
| `src/update.rs` | GitHub release check, download, and Windows self-replace. |
| `packaging/build_deb.rs` | Rust tool that builds the Linux `.deb` package. |
| `src/demo.rs` | Demo chats and scripted replies. |
| `src/theme.rs` | Light/dark palettes and font setup. |
| `assets/NotoEmoji.ttf` | Bundled monochrome emoji font (SIL OFL 1.1). |
| `.github/workflows/build.yml` | CI build and test for Windows and Linux. |

## Disclaimer

WhatsApp is a trademark of Meta Platforms, Inc. RustWA is an independent,
unofficial project and is not endorsed by or affiliated with WhatsApp or Meta.
