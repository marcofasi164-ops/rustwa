use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui;
use egui::Context;

use crate::backend::Backend;
use crate::demo;
use egui::TextureHandle;

use crate::model::{
    BackendCommand, BackendEvent, Chat, ConnectionState, ContactNameRecord, FavoriteSticker,
    IncomingRecord, MediaKind, MediaPayload, Message, MessageStatus, RefreshChat, name_from_jid,
    next_local_id, now_secs, phone_from_jid, phone_to_jid,
};
use crate::i18n::{self, Lang};
use crate::store::{ContactRow, Store};
use crate::theme;
use crate::update::{self, UpdateInfo};

mod main_ui;
mod ui;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum UpdateStatus {
    Idle,
    Checking,
    Available,
    Downloading,
    Ready,
    Error,
}

pub(super) enum UpdateEvent {
    Checked(Result<Option<UpdateInfo>, String>),
    Downloaded(Result<(UpdateInfo, PathBuf), String>),
}

/// Simple salted hash for the local app password. Keeps the plain password
/// out of the settings database; this is a local lock, not disk encryption.
pub(super) fn hash_password(salt: &str, password: &str) -> String {
    let mut state: u64 = 0xcbf29ce484222325;
    for byte in salt.bytes().chain(password.bytes()) {
        state ^= byte as u64;
        state = state.wrapping_mul(0x100000001b3);
    }
    for _ in 0..4096 {
        state ^= state >> 29;
        state = state.wrapping_mul(0x9e3779b97f4a7c15);
        state ^= state << 31;
    }
    format!("{state:016x}")
}

#[derive(Default)]
pub struct LaunchOptions {
    pub demo: bool,
    pub link: bool,
    pub dark: bool,
    pub data_dir: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Onboarding,
    Live,
    Demo,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum OnboardStep {
    Landing,
    Linking,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NavTab {
    Chats,
    Unread,
    Archived,
    Status,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ChatFilter {
    All,
    Groups,
}

pub(super) struct QrState {
    pub code: String,
    pub expires_at: Instant,
    pub total_secs: u64,
}

pub(super) struct DemoPending {
    pub chat_id: String,
    pub typing_at: Instant,
    pub reply_at: Instant,
    pub turn: usize,
}

pub(super) struct Toast {
    pub text: String,
    pub created: Instant,
    pub error: bool,
}

#[derive(Clone)]
pub(super) struct ReplyTarget {
    pub wa_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub text: String,
}

#[derive(Clone)]
pub(super) struct AnimatedSticker {
    pub frames: Vec<TextureHandle>,
    pub durations: Vec<u32>,
    pub started: Instant,
}

#[derive(Clone)]
pub(super) struct StatusItem {
    pub wa_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub text: String,
    pub timestamp: i64,
    pub kind: MediaKind,
    pub media: Option<MediaPayload>,
    pub media_path: String,
}

#[derive(Clone)]
pub(super) struct StatusViewer {
    pub sender_id: String,
    pub index: usize,
    pub started: Instant,
}

pub(super) struct PastePreview {
    pub path: PathBuf,
    pub texture: Option<TextureHandle>,
    pub caption: String,
}

impl AnimatedSticker {
    pub(super) fn current_frame(&self) -> &TextureHandle {
        if self.frames.len() <= 1 {
            return &self.frames[0];
        }
        let total: u32 = self.durations.iter().sum::<u32>().max(1);
        let elapsed = (self.started.elapsed().as_millis() as u32) % total;
        let mut acc = 0u32;
        for (index, duration) in self.durations.iter().enumerate() {
            acc += (*duration).max(20);
            if elapsed < acc {
                return &self.frames[index.min(self.frames.len() - 1)];
            }
        }
        &self.frames[0]
    }
}

pub struct RustwaApp {
    pub(super) dark: bool,
    pub(super) accent: u8,
    pub(super) mode: Mode,
    pub(super) onboard_step: OnboardStep,
    pub(super) data_dir: PathBuf,
    pub(super) config_store: Store,
    pub(super) store: Option<Store>,

    pub(super) chats: Vec<Chat>,
    pub(super) messages: HashMap<String, Vec<Message>>,
    pub(super) selected: Option<String>,
    pub(super) nav: NavTab,
    pub(super) filter: ChatFilter,
    pub(super) search: String,

    pub(super) favorite_stickers: Vec<FavoriteSticker>,
    pub(super) sticker_textures: HashMap<String, TextureHandle>,
    pub(super) animated_stickers: HashMap<String, AnimatedSticker>,
    pub(super) sticker_picker_open: bool,
    pub(super) sticker_resync_sent: bool,
    pub(super) audio: crate::audio::AudioPlayer,
    pub(super) playing_voice: Option<String>,
    pub(super) pending_voice_play: Option<String>,
    pub(super) reply_target: Option<ReplyTarget>,
    pub(super) editing_message: Option<String>,
    pub(super) image_viewer: Option<String>,
    pub(super) profile_open: Option<String>,
    pub(super) paste_preview: Option<PastePreview>,
    pub(super) incoming_call: Option<(String, String, String, bool)>,
    pub(super) active_call: Option<String>,
    pub(super) call_error: Option<String>,
    pub(super) remote_video:
        Option<std::sync::Arc<std::sync::Mutex<Option<(usize, usize, Vec<u8>)>>>>,
    pub(super) remote_video_texture: Option<egui::TextureHandle>,
    pub(super) status_viewer: Option<StatusViewer>,
    pub(super) statuses: Vec<StatusItem>,
    pub(super) presence: HashMap<String, bool>,
    pub(super) typing_chats: HashMap<String, Instant>,
    pub(super) typing_sent: Option<(String, bool)>,
    pub(super) typing_sent_at: Instant,
    pub(super) attach_open: bool,

    pub(super) draft: String,
    pub(super) drafts: HashMap<String, String>,
    pub(super) emoji_open: bool,
    pub(super) chat_search_open: bool,
    pub(super) chat_search: String,
    pub(super) scroll_to_bottom: bool,
    pub(super) composer_focus: bool,

    pub(super) lang: Lang,
    pub(super) locked_now: bool,
    pub(super) lock_salt: String,
    pub(super) lock_hash: String,
    pub(super) lock_input: String,
    pub(super) lock_error: Option<String>,
    pub(super) show_locked: bool,
    pub(super) locked_prompt_open: bool,
    pub(super) locked_prompt_input: String,
    pub(super) locked_prompt_error: Option<String>,
    pub(super) pw_current: String,
    pub(super) pw_new: String,
    pub(super) pw_confirm: String,
    pub(super) pw_error: Option<String>,
    /// Pinned message id per chat id.
    pub(super) pinned: HashMap<String, String>,
    pub(super) update_info: Option<UpdateInfo>,
    pub(super) update_status: UpdateStatus,
    pub(super) update_error: Option<String>,
    pub(super) update_note: Option<String>,
    pub(super) update_rx: Option<Receiver<UpdateEvent>>,
    pub(super) update_announce: Option<String>,
    pub(super) update_banner_dismissed: bool,
    pub(super) auto_update: bool,

    pub(super) settings_open: bool,
    pub(super) new_chat_open: bool,
    pub(super) new_chat_name: String,
    pub(super) new_chat_phone: String,
    pub(super) new_chat_error: Option<String>,
    pub(super) group_dialog_open: bool,
    pub(super) new_group_name: String,
    pub(super) new_group_phones: String,
    pub(super) new_group_error: Option<String>,
    pub(super) creating_group: bool,
    pub(super) confirm_unlink: bool,

    pub(super) backend: Option<Backend>,
    pub(super) backend_tx: Sender<BackendEvent>,
    pub(super) backend_rx: Receiver<BackendEvent>,
    pub(super) egui_ctx: Context,
    pub(super) connection: ConnectionState,
    pub(super) connection_detail: String,
    pub(super) qr: Option<QrState>,
    pub(super) self_jid: Option<String>,

    pub(super) demo_queue: VecDeque<DemoPending>,
    pub(super) demo_turn: usize,
    pub(super) typing_chat: Option<String>,
    pub(super) toast: Option<Toast>,

    /// Resolved contact names keyed by any JID alias of the contact.
    pub(super) contact_names: HashMap<String, (String, u8)>,
    /// Resolved about/status text keyed by chat id.
    pub(super) contact_about: HashMap<String, String>,
    /// Phone/LID alias pairs loaded from the local store.
    pub(super) contact_aliases: Vec<(String, String)>,
    /// Contacts currently in the WhatsApp blocklist, keyed by any JID alias.
    pub(super) blocked: HashSet<String>,
    /// Decoded profile pictures keyed by chat id.
    pub(super) avatars: HashMap<String, TextureHandle>,
    /// Decoded photos and stickers keyed by message wa_id.
    pub(super) media_textures: HashMap<String, TextureHandle>,
    /// Media messages already requested from the backend.
    pub(super) media_requested: HashSet<String>,
    /// Incoming messages for which a read receipt was already sent.
    pub(super) marked_read: HashSet<String>,
    /// History batches waiting to be ingested in small chunks.
    pub(super) pending_history: VecDeque<Vec<IncomingRecord>>,
    pub(super) history_syncing: bool,
    pub(super) history_progress: Option<u8>,
    pub(super) history_last: Option<Instant>,
    pub(super) history_notified: bool,
}

/// Try to extract an image from the system clipboard into a temp file.
/// Returns Some(path) when an image was available and saved.
pub fn clipboard_image_path() -> Option<PathBuf> {
    let dir = std::env::temp_dir().join("rustwa-clipboard");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("clip.png");
    let _ = std::fs::remove_file(&path);

    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $img=[Windows.Forms.Clipboard]::GetImage(); if($img){{ $img.Save('{}'); Write-Output 'OK' }}",
            path.display().to_string().replace('\'', "''")
        );
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .ok()?;
        if output.status.success()
            && path.exists()
            && std::fs::metadata(&path)
                .map(|m| m.len() > 64)
                .unwrap_or(false)
        {
            return Some(path);
        }
        None
    }

    #[cfg(not(target_os = "windows"))]
    {
        // Try Wayland first, then X11.
        let candidates: [(&str, Vec<&str>); 2] = [
            ("wl-paste", vec!["-t", "image/png"]),
            (
                "xclip",
                vec!["-selection", "clipboard", "-t", "image/png", "-o"],
            ),
        ];
        for (prog, args) in candidates {
            if let Ok(output) = std::process::Command::new(prog).args(&args).output() {
                if output.status.success() && !output.stdout.is_empty() {
                    if std::fs::write(&path, &output.stdout).is_ok() {
                        return Some(path);
                    }
                }
            }
        }
        None
    }
}

impl RustwaApp {
    pub fn new(cc: &eframe::CreationContext<'_>, options: LaunchOptions) -> Self {
        theme::setup(&cc.egui_ctx);

        let data_dir = options
            .data_dir
            .or_else(|| std::env::var_os("RUSTWA_DATA_DIR").map(PathBuf::from))
            .unwrap_or_else(|| {
                directories::ProjectDirs::from("app", "RustWA", "RustWA")
                    .map(|dirs| dirs.data_dir().to_path_buf())
                    .unwrap_or_else(|| PathBuf::from(".rustwa-data"))
            });
        let _ = std::fs::create_dir_all(&data_dir);

        let config_store = Store::open(&data_dir.join("settings.db"))
            .expect("the RustWA settings database must be writable");
        let dark = options.dark
            || config_store.get_setting("theme").ok().flatten().as_deref() == Some("dark");
        let accent = config_store
            .get_setting("accent")
            .ok()
            .flatten()
            .and_then(|v| v.parse::<u8>().ok())
            .unwrap_or(0)
            .min(5);

        let lang = Lang::from_code(
            &config_store
                .get_setting("lang")
                .ok()
                .flatten()
                .unwrap_or_default(),
        );
        let lock_salt = config_store
            .get_setting("lock_salt")
            .ok()
            .flatten()
            .unwrap_or_default();
        let lock_hash = config_store
            .get_setting("lock_hash")
            .ok()
            .flatten()
            .unwrap_or_default();
        let auto_update = config_store
            .get_setting("auto_update")
            .ok()
            .flatten()
            .as_deref()
            != Some("0");
        let last_version = config_store
            .get_setting("last_version")
            .ok()
            .flatten()
            .unwrap_or_default();
        // Announce the new version after an update: either a stored older version,
        // or any existing installation that was created before version tracking.
        let had_data = data_dir.join("chats.db").exists()
            || data_dir.join("demo.db").exists()
            || data_dir.join("whatsapp-session.db").exists();
        let update_announce = if last_version != update::CURRENT_VERSION
            && (!last_version.is_empty() || had_data)
        {
            Some(update::CURRENT_VERSION.to_string())
        } else {
            None
        };
        let locked_now = !lock_hash.is_empty();

        let (backend_tx, backend_rx) = mpsc::channel();
        let mut app = Self {
            dark,
            accent,
            lang,
            locked_now,
            lock_salt,
            lock_hash,
            lock_input: String::new(),
            lock_error: None,
            show_locked: false,
            locked_prompt_open: false,
            locked_prompt_input: String::new(),
            locked_prompt_error: None,
            pw_current: String::new(),
            pw_new: String::new(),
            pw_confirm: String::new(),
            pw_error: None,
            pinned: HashMap::new(),
            update_info: None,
            update_status: UpdateStatus::Idle,
            update_error: None,
            update_note: None,
            update_rx: None,
            update_announce,
            update_banner_dismissed: false,
            auto_update,
            mode: Mode::Onboarding,
            onboard_step: OnboardStep::Landing,
            data_dir,
            config_store,
            store: None,
            chats: Vec::new(),
            messages: HashMap::new(),
            selected: None,
            nav: NavTab::Chats,
            filter: ChatFilter::All,
            favorite_stickers: Vec::new(),
            sticker_textures: HashMap::new(),
            animated_stickers: HashMap::new(),
            sticker_picker_open: false,
            sticker_resync_sent: false,
            audio: crate::audio::AudioPlayer::new(),
            playing_voice: None,
            pending_voice_play: None,
            reply_target: None,
            editing_message: None,
            image_viewer: None,
            profile_open: None,
            paste_preview: None,
            incoming_call: None,
            active_call: None,
            call_error: None,
            remote_video: None,
            remote_video_texture: None,
            status_viewer: None,
            statuses: Vec::new(),
            presence: HashMap::new(),
            typing_chats: HashMap::new(),
            typing_sent: None,
            typing_sent_at: Instant::now(),
            attach_open: false,
            search: String::new(),
            draft: String::new(),
            drafts: HashMap::new(),
            emoji_open: false,
            chat_search_open: false,
            chat_search: String::new(),
            scroll_to_bottom: false,
            composer_focus: false,
            settings_open: false,
            new_chat_open: false,
            new_chat_name: String::new(),
            new_chat_phone: String::new(),
            new_chat_error: None,
            group_dialog_open: false,
            new_group_name: String::new(),
            new_group_phones: String::new(),
            new_group_error: None,
            creating_group: false,
            confirm_unlink: false,
            backend: None,
            backend_tx,
            backend_rx,
            egui_ctx: cc.egui_ctx.clone(),
            connection: ConnectionState::Idle,
            connection_detail: String::new(),
            qr: None,
            self_jid: None,
            demo_queue: VecDeque::new(),
            demo_turn: 0,
            typing_chat: None,
            toast: None,
            contact_names: HashMap::new(),
            contact_about: HashMap::new(),
            contact_aliases: Vec::new(),
            blocked: HashSet::new(),
            avatars: HashMap::new(),
            media_textures: HashMap::new(),
            media_requested: HashSet::new(),
            marked_read: HashSet::new(),
            pending_history: VecDeque::new(),
            history_syncing: false,
            history_progress: None,
            history_last: None,
            history_notified: false,
        };

        // If this computer was linked before, open the real chats and reconnect.
        if let Ok(store) = Store::open(&app.chats_db_path()) {
            let linked = store.get_setting("linked").ok().flatten().as_deref() == Some("1");
            if linked {
                app.self_jid = store.get_setting("self_jid").ok().flatten();
                app.store = Some(store);
                app.mode = Mode::Live;
                app.load_store_data();
                app.start_backend(true);
            }
        }

        if options.demo {
            app.open_demo();
        } else if options.link && app.mode == Mode::Onboarding {
            app.link_device();
        }

        if app.update_announce.is_some() {
            let _ = app
                .config_store
                .set_setting("last_version", update::CURRENT_VERSION);
        } else if last_version.is_empty() {
            let _ = app
                .config_store
                .set_setting("last_version", update::CURRENT_VERSION);
        }
        if app.auto_update {
            app.start_update_check();
        }

        let ctx = cc.egui_ctx.clone();
        app.apply_visuals(&ctx);
        app
    }

    // ----- language, lock and updates -----------------------------------------------

    pub(super) fn tr(&self, key: &str) -> &'static str {
        i18n::t(self.lang, key)
    }

    pub(super) fn tf(&self, key: &str, args: &[(&str, &str)]) -> String {
        i18n::tf(self.lang, key, args)
    }

    pub(super) fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        let _ = self.config_store.set_setting("lang", lang.code());
        self.egui_ctx.request_repaint();
    }

    pub(super) fn password_is_set(&self) -> bool {
        !self.lock_hash.is_empty()
    }

    pub(super) fn verify_password(&self, input: &str) -> bool {
        self.password_is_set() && hash_password(&self.lock_salt, input) == self.lock_hash
    }

    pub(super) fn set_app_password(&mut self, new: &str) {
        let salt_source = format!(
            "{}:{}:{}",
            now_secs(),
            std::process::id(),
            next_local_id()
        );
        self.lock_salt = hash_password(&salt_source, "rustwa-salt");
        self.lock_hash = hash_password(&self.lock_salt, new);
        let _ = self
            .config_store
            .set_setting("lock_salt", &self.lock_salt);
        let _ = self
            .config_store
            .set_setting("lock_hash", &self.lock_hash);
        self.pw_current.clear();
        self.pw_new.clear();
        self.pw_confirm.clear();
        self.pw_error = None;
        let msg = self.tr("password_set").to_string();
        self.show_toast(msg, false);
    }

    pub(super) fn remove_app_password(&mut self) {
        self.lock_salt.clear();
        self.lock_hash.clear();
        let _ = self.config_store.set_setting("lock_salt", "");
        let _ = self.config_store.set_setting("lock_hash", "");
        self.locked_now = false;
        self.show_locked = false;
        self.locked_prompt_open = false;
        self.pw_current.clear();
        self.pw_new.clear();
        self.pw_confirm.clear();
        self.pw_error = None;
        let msg = self.tr("password_removed").to_string();
        self.show_toast(msg, false);
    }

    pub(super) fn toggle_lock_chat(&mut self, chat_id: &str) {
        let mut locked = false;
        if let Some(chat) = self.chats.iter_mut().find(|chat| chat.id == chat_id) {
            chat.locked = !chat.locked;
            locked = chat.locked;
            let chat = chat.clone();
            if let Some(store) = &self.store {
                let _ = store.save_chat(&chat);
            }
        }
        if locked && self.selected.as_deref() == Some(chat_id) {
            self.selected = None;
            self.draft.clear();
        }
        let msg = if locked {
            self.tr("chat_locked_toast").to_string()
        } else {
            self.tr("chat_unlocked_toast").to_string()
        };
        self.show_toast(msg, false);
    }

    pub(super) fn pinned_text_for(&self, chat_id: &str) -> Option<String> {
        let wa_id = self.pinned.get(chat_id)?;
        let msgs = self.messages.get(chat_id)?;
        let msg = msgs.iter().find(|m| &m.wa_id == wa_id || &m.id == wa_id)?;
        if msg.text.trim().is_empty() {
            Some(msg.text.clone())
        } else {
            Some(clip(&single_line(&msg.text), 90))
        }
    }

    pub(super) fn request_pin_message(&mut self, msg: &Message, pin: bool) {
        let Some(chat_id) = self.selected.clone() else {
            return;
        };
        let Some(chat) = self.chats.iter().find(|c| c.id == chat_id).cloned() else {
            return;
        };
        let wa_id = if msg.wa_id.is_empty() {
            msg.id.clone()
        } else {
            msg.wa_id.clone()
        };
        if self.mode != Mode::Live {
            if pin {
                self.pinned.insert(chat_id.clone(), wa_id);
            } else {
                self.pinned.remove(&chat_id);
            }
            return;
        }
        let sent = self.backend.as_ref().is_some_and(|backend| {
            backend.send(BackendCommand::PinMessage {
                chat_jid: chat.id.clone(),
                target_wa_id: wa_id,
                target_sender: msg.sender_id.clone(),
                from_me: msg.from_me,
                is_group: chat.is_group,
                pin,
            })
        });
        if !sent {
            let text = self.tr("msg_pin_failed").to_string();
            self.show_toast(text, true);
        }
    }

    pub(super) fn start_update_check(&mut self) {
        if self.update_rx.is_some()
            || matches!(
                self.update_status,
                UpdateStatus::Checking | UpdateStatus::Downloading
            )
        {
            return;
        }
        self.update_status = UpdateStatus::Checking;
        self.update_error = None;
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let result = update::check_latest();
            let _ = tx.send(UpdateEvent::Checked(result));
            ctx.request_repaint();
        });
    }

    pub(super) fn start_update_download(&mut self) {
        let Some(info) = self.update_info.clone() else {
            return;
        };
        if matches!(
            self.update_status,
            UpdateStatus::Downloading | UpdateStatus::Ready
        ) {
            return;
        }
        self.update_status = UpdateStatus::Downloading;
        self.update_error = None;
        let data_dir = self.data_dir.clone();
        let ctx = self.egui_ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let dest = if update::supports_self_replace() {
                update::pending_exe(&data_dir)
            } else {
                info.staged(&data_dir)
            };
            let result = update::download(&info.url, &dest).map(|_| (info.clone(), dest));
            let _ = tx.send(UpdateEvent::Downloaded(result));
            ctx.request_repaint();
        });
    }

    pub(super) fn install_downloaded_update(&mut self) {
        if !update::supports_self_replace() {
            return;
        }
        if update::restart_app(&self.data_dir) {
            std::process::exit(0);
        }
        let text = self.tr("update_install_failed").to_string();
        self.update_error = Some(text);
        self.egui_ctx.request_repaint();
    }

    pub(super) fn poll_update(&mut self) {
        let mut events = Vec::new();
        let mut disconnected = false;
        if let Some(rx) = &self.update_rx {
            loop {
                match rx.try_recv() {
                    Ok(event) => events.push(event),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for event in events {
            match event {
                UpdateEvent::Checked(Ok(Some(info))) => {
                    self.update_info = Some(info);
                    self.update_status = UpdateStatus::Available;
                    self.update_banner_dismissed = false;
                }
                UpdateEvent::Checked(Ok(None)) => {
                    self.update_status = UpdateStatus::Idle;
                }
                UpdateEvent::Checked(Err(_)) => {
                    self.update_status = UpdateStatus::Error;
                    self.update_error = Some(self.tr("update_error").to_string());
                }
                UpdateEvent::Downloaded(Ok((info, path))) => {
                    self.update_info = Some(info);
                    self.update_status = UpdateStatus::Ready;
                    let path_text = path.display().to_string();
                    let note = if update::supports_self_replace() {
                        self.tr("update_ready").to_string()
                    } else {
                        self.tf("update_linux_ready", &[("path", &path_text)])
                    };
                    self.update_note = Some(note);
                    self.update_banner_dismissed = false;
                }
                UpdateEvent::Downloaded(Err(err)) => {
                    eprintln!("RustWA: update download failed: {err}");
                    self.update_status = UpdateStatus::Error;
                    self.update_error = Some(self.tr("update_error").to_string());
                }
            }
        }
        if disconnected {
            self.update_rx = None;
        } else if self.update_rx.is_some() {
            self.egui_ctx
                .request_repaint_after(Duration::from_millis(120));
        }
    }

    // ----- paths and data loading ------------------------------------------------

    fn real_db_path(&self) -> PathBuf {
        self.data_dir.join("chats.db")
    }

    fn demo_db_path(&self) -> PathBuf {
        self.data_dir.join("demo.db")
    }

    pub(super) fn chats_db_path(&self) -> PathBuf {
        self.real_db_path()
    }

    pub(super) fn session_db_path(&self) -> PathBuf {
        self.data_dir.join("whatsapp-session.db")
    }

    pub(super) fn load_store_data(&mut self) {
        self.chats = self
            .store
            .as_ref()
            .and_then(|store| store.load_chats().ok())
            .unwrap_or_default();
        self.contact_names.clear();
        self.contact_aliases = self
            .store
            .as_ref()
            .and_then(|store| store.load_contact_alias_pairs().ok())
            .unwrap_or_default();
        if let Some(store) = &self.store {
            if let Ok(rows) = store.load_contact_names() {
                let mut phone_names: HashMap<String, String> = HashMap::new();
                for row in &rows {
                    self.contact_names
                        .insert(row.jid.clone(), (row.name.clone(), row.priority));
                    let phone = phone_from_jid(&row.jid);
                    if phone.len() > 1 {
                        phone_names
                            .entry(phone)
                            .or_insert_with(|| first_name(&row.name));
                    }
                }
                // Repair stored names and group previews from contacts saved earlier.
                for chat in self.chats.iter_mut() {
                    let mut dirty = false;
                    if let Some((name, _)) = self.contact_names.get(&chat.id) {
                        if !chat.is_group && chat.name != *name {
                            chat.name = name.clone();
                            dirty = true;
                        }
                    }
                    if chat.is_group {
                        if let Some((head, rest)) = chat.last_preview.split_once(": ") {
                            if is_phone_like(head) {
                                if let Some(name) = phone_names.get(head.trim()) {
                                    chat.last_preview = format!("{name}: {rest}");
                                    dirty = true;
                                }
                            }
                        }
                    }
                    if dirty {
                        let _ = store.save_chat(chat);
                    }
                }
            }
        }
        self.messages.clear();
        self.drafts.clear();
        self.draft.clear();
        self.selected = None;
        self.merge_duplicate_chats();
        self.sort_chats();
        self.load_cached_avatars();
        self.load_favorite_stickers();
    }

    pub(super) fn sort_chats(&mut self) {
        self.chats.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.last_time.cmp(&a.last_time))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
    }

    pub(super) fn filtered_indices(&self) -> Vec<usize> {
        let query = self.search.trim().to_lowercase();
        self.chats
            .iter()
            .enumerate()
            .filter(|(_, chat)| {
                let tab_ok = match self.nav {
                    NavTab::Chats => !chat.archived,
                    NavTab::Unread => !chat.archived && chat.unread > 0,
                    NavTab::Archived => chat.archived,
                    NavTab::Status => false,
                };
                let filter_ok = match self.filter {
                    ChatFilter::All => true,
                    ChatFilter::Groups => chat.is_group,
                };
                let search_ok = query.is_empty()
                    || chat.name.to_lowercase().contains(&query)
                    || chat.last_preview.to_lowercase().contains(&query)
                    || chat.phone.to_lowercase().contains(&query);
                let visibility_ok = !chat.locked || self.show_locked;
                tab_ok && filter_ok && search_ok && visibility_ok
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub(super) fn selected_chat(&self) -> Option<&Chat> {
        let id = self.selected.as_deref()?;
        self.chats.iter().find(|chat| chat.id == id)
    }

    // ----- mode changes -----------------------------------------------------------

    pub(super) fn link_device(&mut self) {
        self.stop_backend();
        match Store::open(&self.real_db_path()) {
            Ok(store) => {
                // A logged-out or stale session cannot pair again. Start a clean
                // protocol session while keeping local chats and contacts.
                let linked = store.get_setting("linked").ok().flatten().as_deref() == Some("1");
                if !linked {
                    self.clear_session_files();
                }
                self.store = Some(store);
                self.mode = Mode::Live;
                self.onboard_step = OnboardStep::Linking;
                self.nav = NavTab::Chats;
                self.filter = ChatFilter::All;
                self.load_store_data();
                self.start_backend(false);
            }
            Err(err) => self.show_toast(format!("Could not open local storage: {err:#}"), true),
        }
    }

    pub(super) fn retry_linking(&mut self) {
        if self.mode != Mode::Live {
            return;
        }
        let linked = self
            .store
            .as_ref()
            .and_then(|store| store.get_setting("linked").ok().flatten())
            .as_deref()
            == Some("1");
        if !linked {
            self.clear_session_files();
        }
        self.start_backend(false);
    }

    fn clear_session_files(&self) {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let path = self.data_dir.join(format!("whatsapp-session.db{suffix}"));
            for _ in 0..5 {
                if std::fs::remove_file(&path).is_ok() || !path.exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(60));
            }
        }
    }

    pub(super) fn open_demo(&mut self) {
        self.stop_backend();
        self.demo_queue.clear();
        self.demo_turn = 0;
        self.typing_chat = None;
        match Store::open(&self.demo_db_path()) {
            Ok(store) => {
                let chats = match demo::seed_demo(&store) {
                    Ok(chats) => chats,
                    Err(err) => {
                        self.show_toast(format!("Could not prepare the demo: {err:#}"), true);
                        return;
                    }
                };
                self.store = Some(store);
                self.chats = chats;
                self.messages.clear();
                self.drafts.clear();
                self.draft.clear();
                self.mode = Mode::Demo;
                self.connection = ConnectionState::Idle;
                self.connection_detail.clear();
                self.qr = None;
                self.contact_names.clear();
                self.blocked.clear();
                self.avatars.clear();
                self.audio.stop();
                self.playing_voice = None;
                self.pending_voice_play = None;
                self.sticker_picker_open = false;
                self.reply_target = None;
                self.image_viewer = None;
                self.status_viewer = None;
                self.statuses.clear();
                self.attach_open = false;
                self.presence.clear();
                self.typing_chats.clear();
                self.animated_stickers.clear();
                self.history_syncing = false;
                self.history_progress = None;
                self.history_last = None;
                self.history_notified = false;
                self.selected = None;
                self.nav = NavTab::Chats;
                self.filter = ChatFilter::All;
                self.search.clear();
                self.sort_chats();
                if let Some(chat) = self
                    .chats
                    .iter()
                    .find(|chat| chat.id == "demo:maya")
                    .or_else(|| self.chats.iter().find(|chat| !chat.archived))
                {
                    let id = chat.id.clone();
                    self.open_chat(&id);
                }
            }
            Err(err) => self.show_toast(format!("Could not open the demo database: {err:#}"), true),
        }
    }

    pub(super) fn go_welcome(&mut self) {
        self.stop_backend();
        self.store = None;
        self.mode = Mode::Onboarding;
        self.onboard_step = OnboardStep::Landing;
        self.chats.clear();
        self.messages.clear();
        self.drafts.clear();
        self.draft.clear();
        self.selected = None;
        self.nav = NavTab::Chats;
        self.filter = ChatFilter::All;
        self.search.clear();
        self.draft.clear();
        self.chat_search_open = false;
        self.chat_search.clear();
        self.settings_open = false;
        self.new_chat_open = false;
        self.confirm_unlink = false;
        self.qr = None;
        self.connection = ConnectionState::Idle;
        self.connection_detail.clear();
        self.demo_queue.clear();
        self.typing_chat = None;
        self.self_jid = None;
        self.new_chat_error = None;
        self.emoji_open = false;
        self.scroll_to_bottom = false;
        self.contact_names.clear();
        self.blocked.clear();
        self.avatars.clear();
        self.media_textures.clear();
        self.animated_stickers.clear();
        self.favorite_stickers.clear();
        self.sticker_resync_sent = false;
        self.contact_aliases.clear();
        self.sticker_textures.clear();
        self.sticker_picker_open = false;
        self.reply_target = None;
        self.editing_message = None;
        self.image_viewer = None;
        self.status_viewer = None;
        self.statuses.clear();
        self.attach_open = false;
        self.presence.clear();
        self.typing_chats.clear();
        self.audio.stop();
        self.playing_voice = None;
        self.pending_voice_play = None;
        self.media_requested.clear();
        self.marked_read.clear();
        self.pending_history.clear();
        self.history_syncing = false;
        self.history_progress = None;
        self.history_last = None;
        self.history_notified = false;
    }

    pub(super) fn start_backend(&mut self, auto_reconnect: bool) {
        self.stop_backend();
        self.history_syncing = false;
        self.history_progress = None;
        self.history_last = None;
        self.history_notified = false;
        self.connection = ConnectionState::Starting;
        self.connection_detail = if auto_reconnect {
            "Reconnecting to your linked session…".to_string()
        } else {
            "Preparing secure pairing…".to_string()
        };
        self.qr = None;
        if self.self_jid.is_none() {
            self.self_jid = self
                .store
                .as_ref()
                .and_then(|store| store.get_setting("self_jid").ok().flatten());
        }
        let session_path = self.session_db_path();
        self.backend = Some(Backend::start(
            self.backend_tx.clone(),
            self.egui_ctx.clone(),
            session_path,
            self.data_dir.join("media"),
        ));
    }

    pub(super) fn stop_backend(&mut self) {
        self.backend = None;
        self.qr = None;
    }

    // ----- chat actions -----------------------------------------------------------

    pub(super) fn open_chat(&mut self, chat_id: &str) {
        let id = chat_id.to_string();
        if self.selected.as_deref() != Some(id.as_str()) {
            if self.media_textures.len() > 60 {
                self.media_textures.clear();
                self.animated_stickers.clear();
            }
            if let Some(previous) = self.selected.clone() {
                if self.draft.is_empty() {
                    self.drafts.remove(&previous);
                } else {
                    self.drafts.insert(previous, self.draft.clone());
                }
            }
            self.draft = self.drafts.remove(&id).unwrap_or_default();
        }
        if !self.messages.contains_key(&id) {
            let loaded = self
                .store
                .as_ref()
                .and_then(|store| store.load_messages(&id, 500).ok())
                .unwrap_or_default();
            self.messages.insert(id.clone(), loaded);
        }
        self.selected = Some(id.clone());
        self.chat_search_open = false;
        self.chat_search.clear();
        self.emoji_open = false;
        self.attach_open = false;
        self.reply_target = None;
        self.sticker_picker_open = false;
        self.scroll_to_bottom = true;
        self.composer_focus = true;
        let mut had_unread = false;
        if let Some(chat) = self.chats.iter_mut().find(|chat| chat.id == id) {
            if chat.unread > 0 {
                had_unread = true;
                chat.unread = 0;
                let chat = chat.clone();
                if let Some(store) = &self.store {
                    let _ = store.save_chat(&chat);
                }
            }
        }
        self.prepare_chat_media(&id);
        if had_unread {
            self.mark_chat_read_backend(&id, None);
        }
    }

    fn media_dir(&self) -> PathBuf {
        self.data_dir.join("media")
    }

    pub(super) fn load_media_texture(&mut self, key: &str, file_name: &str, kind: MediaKind) {
        if self.media_textures.contains_key(key) {
            return;
        }
        let path = self.media_dir().join(file_name);
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        if kind == MediaKind::Sticker {
            if let Some((frames, durations)) = ui::decode_animated_sticker(&bytes) {
                if frames.len() > 1 {
                    let textures: Vec<TextureHandle> = frames
                        .into_iter()
                        .enumerate()
                        .map(|(index, image)| {
                            self.egui_ctx.load_texture(
                                format!("media-{key}-anim-{index}"),
                                image,
                                egui::TextureOptions::LINEAR,
                            )
                        })
                        .collect();
                    if let Some(first) = textures.first() {
                        self.media_textures.insert(key.to_string(), first.clone());
                    }
                    self.animated_stickers.insert(
                        key.to_string(),
                        AnimatedSticker {
                            frames: textures,
                            durations,
                            started: Instant::now(),
                        },
                    );
                    return;
                }
            }
        }
        let Some(image) = ui::decode_media_image(&bytes, kind) else {
            eprintln!("RustWA: could not decode media file {}", path.display());
            return;
        };
        let texture =
            self.egui_ctx
                .load_texture(format!("media-{key}"), image, egui::TextureOptions::LINEAR);
        self.media_textures.insert(key.to_string(), texture);
    }

    fn prepare_chat_media(&mut self, chat_id: &str) {
        let Some(msgs) = self.messages.get(chat_id).cloned() else {
            return;
        };
        let mut to_load: Vec<(String, String, MediaKind)> = Vec::new();
        let mut to_request: Vec<(String, MediaKind, MediaPayload)> = Vec::new();
        let mut texture_budget = 6usize;
        for msg in msgs.iter().rev() {
            if !msg.kind.is_downloadable() {
                continue;
            }
            let key = if msg.wa_id.is_empty() {
                msg.id.clone()
            } else {
                msg.wa_id.clone()
            };
            if !msg.media_path.is_empty() {
                if matches!(msg.kind, MediaKind::Image | MediaKind::Sticker)
                    && !self.media_textures.contains_key(&key)
                    && texture_budget > 0
                {
                    texture_budget -= 1;
                    to_load.push((key, msg.media_path.clone(), msg.kind));
                }
            } else if let Some(payload) = &msg.media {
                if !payload.direct_path.is_empty()
                    && !self.media_requested.contains(&key)
                    && to_request.len() < 25
                {
                    self.media_requested.insert(key.clone());
                    to_request.push((key, msg.kind, payload.clone()));
                }
            }
        }
        for (key, file_name, kind) in to_load {
            self.load_media_texture(&key, &file_name, kind);
        }
        if self.mode == Mode::Live && self.connection == ConnectionState::Connected {
            if let Some(backend) = &self.backend {
                for (wa_id, kind, payload) in to_request {
                    let (sender_id, from_me) = msgs
                        .iter()
                        .find(|m| m.wa_id == wa_id || m.id == wa_id)
                        .map(|m| (m.sender_id.clone(), m.from_me))
                        .unwrap_or((String::new(), false));
                    backend.send(BackendCommand::DownloadMedia {
                        chat_id: chat_id.to_string(),
                        wa_id,
                        kind,
                        payload,
                        sender_id,
                        from_me,
                    });
                }
            }
        }
    }

    pub(super) fn request_media_download(&mut self, chat_id: &str, wa_id: &str) {
        if self.mode != Mode::Live || self.connection != ConnectionState::Connected {
            return;
        }
        let Some(msg) = self
            .messages
            .get(chat_id)
            .and_then(|msgs| msgs.iter().find(|m| m.wa_id == wa_id || m.id == wa_id))
            .cloned()
        else {
            return;
        };
        let key = if msg.wa_id.is_empty() {
            msg.id.clone()
        } else {
            msg.wa_id.clone()
        };
        if !msg.media_path.is_empty() {
            match msg.kind {
                MediaKind::Voice => self.play_voice(&key, &msg.media_path),
                MediaKind::Video | MediaKind::VideoNote | MediaKind::Document => {
                    let path = self.media_dir().join(&msg.media_path);
                    ui::open_media_file(&path);
                }
                _ => {}
            }
            return;
        }
        let Some(payload) = msg.media.clone() else {
            return;
        };
        if payload.direct_path.is_empty() {
            return;
        }
        if msg.kind == MediaKind::Voice {
            self.pending_voice_play = Some(key.clone());
        }
        self.media_requested.insert(key.clone());
        if let Some(backend) = &self.backend {
            let sent = backend.send(BackendCommand::DownloadMedia {
                chat_id: chat_id.to_string(),
                wa_id: key,
                kind: msg.kind,
                payload,
                sender_id: msg.sender_id.clone(),
                from_me: msg.from_me,
            });
            if !sent {
                self.show_toast("The WhatsApp connection is not ready.".to_string(), true);
            } else {
                self.show_toast("Downloading media…".to_string(), false);
            }
        }
    }

    fn alias_component(&self, jid: &str) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![jid.to_string()];
        while let Some(current) = stack.pop() {
            if !seen.insert(current.clone()) {
                continue;
            }
            for (a, b) in &self.contact_aliases {
                if a == &current && !seen.contains(b) {
                    stack.push(b.clone());
                }
                if b == &current && !seen.contains(a) {
                    stack.push(a.clone());
                }
            }
        }
        seen.into_iter().collect()
    }

    fn canonical_chat_id(&self, chat_id: &str) -> String {
        if self
            .chats
            .iter()
            .any(|chat| chat.id == chat_id && !chat.is_group)
        {
            return chat_id.to_string();
        }
        let component = self.alias_component(chat_id);
        if let Some(chat) = self
            .chats
            .iter()
            .find(|chat| !chat.is_group && component.contains(&chat.id))
        {
            return chat.id.clone();
        }
        chat_id.to_string()
    }

    fn merge_duplicate_chats(&mut self) {
        if self.contact_aliases.is_empty() || self.chats.len() < 2 {
            return;
        }
        let mut plan: Vec<(String, String)> = Vec::new();
        let mut visited = std::collections::HashSet::new();
        for (a, b) in self.contact_aliases.clone() {
            for seed in [a, b] {
                if visited.contains(&seed) {
                    continue;
                }
                let component = self.alias_component(&seed);
                for jid in &component {
                    visited.insert(jid.clone());
                }
                let mut indices: Vec<usize> = self
                    .chats
                    .iter()
                    .enumerate()
                    .filter(|(_, chat)| !chat.is_group && component.contains(&chat.id))
                    .map(|(index, _)| index)
                    .collect();
                if indices.len() < 2 {
                    continue;
                }
                indices.sort_by(|&left, &right| {
                    let a = &self.chats[left];
                    let b = &self.chats[right];
                    b.last_time.cmp(&a.last_time).then_with(|| {
                        b.id.ends_with("@s.whatsapp.net")
                            .cmp(&a.id.ends_with("@s.whatsapp.net"))
                    })
                });
                let primary = self.chats[indices[0]].id.clone();
                for index in indices.into_iter().skip(1) {
                    let duplicate = self.chats[index].id.clone();
                    if duplicate != primary {
                        plan.push((primary.clone(), duplicate));
                    }
                }
            }
        }
        if plan.is_empty() {
            return;
        }
        let mut changed = false;
        for (primary, duplicate) in plan {
            if !self.chats.iter().any(|chat| chat.id == primary)
                || !self.chats.iter().any(|chat| chat.id == duplicate)
            {
                continue;
            }
            let primary_index = self
                .chats
                .iter()
                .position(|chat| chat.id == primary)
                .expect("primary exists");
            let duplicate_index = self
                .chats
                .iter()
                .position(|chat| chat.id == duplicate)
                .expect("duplicate exists");
            let duplicate_chat = self.chats[duplicate_index].clone();
            let mut primary_chat = self.chats[primary_index].clone();
            if duplicate_chat.last_time > primary_chat.last_time {
                primary_chat.last_time = duplicate_chat.last_time;
                primary_chat.last_preview = duplicate_chat.last_preview.clone();
            }
            primary_chat.unread = primary_chat.unread.saturating_add(duplicate_chat.unread);
            if let Some(store) = &self.store {
                let _ = store.merge_chat_into(&primary, &duplicate);
                let _ = store.save_chat(&primary_chat);
            }
            if let Some(msgs) = self.messages.remove(&duplicate) {
                let target = self.messages.entry(primary.clone()).or_default();
                target.extend(msgs);
                target.sort_by(|a, b| a.timestamp.cmp(&b.timestamp).then_with(|| a.id.cmp(&b.id)));
                if target.len() > 700 {
                    let remove = target.len() - 700;
                    target.drain(0..remove);
                }
            }
            if self.selected.as_deref() == Some(duplicate.as_str()) {
                self.selected = Some(primary.clone());
            }
            if let Some(draft) = self.drafts.remove(&duplicate) {
                self.drafts.entry(primary.clone()).or_insert(draft);
            }
            if let Some(texture) = self.avatars.remove(&duplicate) {
                self.avatars.entry(primary.clone()).or_insert(texture);
            }
            self.chats.retain(|chat| chat.id != duplicate);
            if let Some(slot) = self.chats.iter_mut().find(|chat| chat.id == primary) {
                *slot = primary_chat;
            }
            changed = true;
        }
        if changed {
            self.sort_chats();
        }
    }

    pub(super) fn request_status_download(&mut self, wa_id: &str) {
        if self.mode != Mode::Live || self.connection != ConnectionState::Connected {
            return;
        }
        let Some(status) = self
            .statuses
            .iter()
            .find(|item| item.wa_id == wa_id)
            .cloned()
        else {
            return;
        };
        if !status.media_path.is_empty() {
            if matches!(status.kind, MediaKind::Image | MediaKind::Sticker) {
                self.load_media_texture(wa_id, &status.media_path, status.kind);
            }
            return;
        }
        let Some(payload) = status.media.clone() else {
            return;
        };
        if payload.direct_path.is_empty() {
            return;
        }
        if !self.media_requested.insert(wa_id.to_string()) {
            return;
        }
        if let Some(backend) = &self.backend {
            backend.send(BackendCommand::DownloadMedia {
                chat_id: "status@broadcast".to_string(),
                wa_id: wa_id.to_string(),
                kind: status.kind,
                payload,
                sender_id: status.sender_id.clone(),
                from_me: false,
            });
        }
    }

    pub(super) fn retry_missing_stickers(&mut self) {
        let missing: Vec<FavoriteSticker> = self
            .favorite_stickers
            .iter()
            .filter(|sticker| !self.sticker_textures.contains_key(&sticker.filehash))
            .cloned()
            .collect();
        if missing.is_empty() {
            return;
        }
        for sticker in &missing {
            if sticker.file_name.is_empty() {
                self.request_sticker_download(&sticker.filehash, &sticker.payload);
            } else {
                self.load_sticker_texture(&sticker.filehash, &sticker.file_name);
            }
        }
        if self.mode == Mode::Live
            && self.connection == ConnectionState::Connected
            && !self.sticker_resync_sent
        {
            self.sticker_resync_sent = true;
            if let Some(backend) = &self.backend {
                backend.send(BackendCommand::ResyncStickers);
            }
        }
    }

    pub(super) fn expand_emoji_shortcodes(&mut self) {
        const SHORTCODES: &[(&str, &str)] = &[
            ("sob", "😭"),
            ("joy", "😂"),
            ("heart", "❤️"),
            ("thumbsup", "👍"),
            ("thumbsdown", "👎"),
            ("fire", "🔥"),
            ("smile", "😊"),
            ("cry", "😢"),
            ("angry", "😠"),
            ("laughing", "😆"),
            ("wink", "😉"),
            ("ok_hand", "👌"),
            ("clap", "👏"),
            ("pray", "🙏"),
            ("rocket", "🚀"),
            ("tada", "🎉"),
        ];
        for (code, emoji) in SHORTCODES {
            let needle = format!(":{code}:");
            if self.draft.contains(&needle) {
                self.draft = self.draft.replace(&needle, emoji);
            }
        }
    }

    fn play_notification_sound(&self) {
        if let Ok(Some(path)) = self.config_store.get_setting("notification_sound") {
            if !path.trim().is_empty() && std::path::Path::new(&path).exists() {
                #[cfg(target_os = "windows")]
                {
                    let _ = std::process::Command::new("cmd")
                        .args(["/c", "start", "", &path])
                        .spawn();
                    return;
                }
                #[cfg(not(target_os = "windows"))]
                {
                    let _ = std::process::Command::new("paplay")
                        .arg(&path)
                        .spawn()
                        .or_else(|_| {
                            std::process::Command::new("ffplay")
                                .args(["-nodisp", "-autoexit", "-loglevel", "quiet"])
                                .arg(&path)
                                .spawn()
                        });
                    return;
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            let _ = std::process::Command::new("rundll32")
                .args(["user32.dll,MessageBeep"])
                .spawn();
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = std::process::Command::new("paplay")
                .arg("/usr/share/sounds/freedesktop/stereo/message.oga")
                .spawn();
        }
    }

    fn play_voice(&mut self, key: &str, file_name: &str) {
        if self.audio.is_playing(key) {
            self.audio.stop();
            self.playing_voice = None;
            return;
        }
        let path = self.media_dir().join(file_name);
        match self.audio.play_file(key, &path) {
            Ok(_) => {
                self.playing_voice = Some(key.to_string());
            }
            Err(err) => {
                eprintln!("RustWA: in-app audio playback failed: {err}");
                ui::open_media_file(&path);
                self.show_toast(
                    "Could not play audio in the app. Opened the system player.".to_string(),
                    true,
                );
            }
        }
    }

    fn load_sticker_texture(&mut self, filehash: &str, file_name: &str) {
        if self.sticker_textures.contains_key(filehash) || file_name.is_empty() {
            return;
        }
        let path = self.media_dir().join(file_name);
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        let Some(image) = ui::decode_media_image(&bytes, MediaKind::Sticker) else {
            eprintln!("RustWA: could not decode sticker {}", path.display());
            return;
        };
        let texture = self.egui_ctx.load_texture(
            format!("sticker-{filehash}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        self.sticker_textures.insert(filehash.to_string(), texture);
    }

    fn request_sticker_download(&mut self, filehash: &str, payload: &MediaPayload) {
        if self.mode != Mode::Live || self.connection != ConnectionState::Connected {
            return;
        }
        if payload.direct_path.is_empty() || payload.media_key.len() != 32 {
            return;
        }
        let key = format!("sticker:{filehash}");
        if !self.media_requested.insert(key) {
            return;
        }
        if let Some(backend) = &self.backend {
            backend.send(BackendCommand::DownloadSticker {
                filehash: filehash.to_string(),
                payload: payload.clone(),
            });
        }
    }

    fn load_favorite_stickers(&mut self) {
        let Some(store) = &self.store else {
            return;
        };
        let rows = store.load_favorite_stickers().unwrap_or_default();
        self.favorite_stickers = rows;
        let stickers = self.favorite_stickers.clone();
        for sticker in stickers {
            if !sticker.file_name.is_empty() {
                self.load_sticker_texture(&sticker.filehash, &sticker.file_name);
            } else {
                self.request_sticker_download(&sticker.filehash, &sticker.payload);
            }
        }
    }

    pub(super) fn send_photo(&mut self, path: PathBuf, caption_override: Option<String>) {
        let Some(chat_id) = self.selected.clone() else {
            return;
        };
        let Some(chat) = self.chats.iter().find(|chat| chat.id == chat_id).cloned() else {
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            self.show_toast("Could not read the selected photo.".to_string(), true);
            return;
        };
        if bytes.is_empty() || bytes.len() > 16 * 1024 * 1024 {
            self.show_toast("Choose a photo smaller than 16 MB.".to_string(), true);
            return;
        }
        let ext = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("jpg")
            .to_ascii_lowercase();
        let (mime, ext) = match ext.as_str() {
            "png" => ("image/png", "png"),
            "webp" => ("image/webp", "webp"),
            _ => ("image/jpeg", "jpg"),
        };
        let caption = caption_override.unwrap_or_else(|| self.draft.trim_end().to_string());
        let local_id = next_local_id();
        let file_name = format!("{local_id}.{ext}");
        let media_dir = self.media_dir();
        let _ = std::fs::create_dir_all(&media_dir);
        if std::fs::write(media_dir.join(&file_name), &bytes).is_err() {
            self.show_toast("Could not save the photo locally.".to_string(), true);
            return;
        }
        let text = if caption.trim().is_empty() {
            "Photo".to_string()
        } else {
            caption.clone()
        };
        let now = now_secs();
        let msg = Message {
            id: local_id.clone(),
            chat_id: chat_id.clone(),
            wa_id: String::new(),
            sender_id: "me".to_string(),
            sender_name: "You".to_string(),
            text: text.clone(),
            timestamp: now,
            from_me: true,
            status: MessageStatus::Pending,
            kind: MediaKind::Image,
            media: None,
            media_path: file_name.clone(),
            reply_to_id: String::new(),
            reply_to_sender: String::new(),
            reply_to_text: String::new(),
            mentioned: false,
            reactions: Vec::new(),
            deleted: false,
            audio_path: String::new(),
        };
        if let Some(store) = &self.store {
            let _ = store.insert_message(&msg);
        }
        self.messages.entry(chat_id.clone()).or_default().push(msg);
        self.load_media_texture(&local_id, &file_name, MediaKind::Image);
        if let Some(chat) = self.chats.iter_mut().find(|c| c.id == chat_id) {
            chat.last_preview = preview_for(chat, true, "You", &text);
            chat.last_time = now;
            chat.unread = 0;
            let updated = chat.clone();
            if let Some(store) = &self.store {
                let _ = store.save_chat(&updated);
            }
        }
        self.draft.clear();
        self.drafts.remove(&chat_id);
        self.emoji_open = false;
        self.sticker_picker_open = false;
        self.scroll_to_bottom = true;
        self.composer_focus = true;
        self.sort_chats();
        match self.mode {
            Mode::Demo => self.mark_local_status(&local_id, MessageStatus::Sent),
            Mode::Live => {
                let sent = self.backend.as_ref().is_some_and(|backend| {
                    backend.send(BackendCommand::SendMedia {
                        chat_jid: chat.id.clone(),
                        local_id: local_id.clone(),
                        kind: MediaKind::Image,
                        path: path.to_string_lossy().to_string(),
                        mime: mime.to_string(),
                        caption: if caption.trim().is_empty() {
                            String::new()
                        } else {
                            caption
                        },
                    })
                });
                if !sent {
                    self.mark_local_status(&local_id, MessageStatus::Failed);
                    self.show_toast(
                        "The WhatsApp connection is not ready. Try again in a moment.".to_string(),
                        true,
                    );
                }
            }
            Mode::Onboarding => {}
        }
    }

    pub(super) fn send_sticker(&mut self, filehash: &str) {
        let Some(chat_id) = self.selected.clone() else {
            return;
        };
        let Some(chat) = self.chats.iter().find(|chat| chat.id == chat_id).cloned() else {
            return;
        };
        let Some(sticker) = self
            .favorite_stickers
            .iter()
            .find(|s| s.filehash == filehash)
            .cloned()
        else {
            return;
        };
        if sticker.file_name.is_empty() {
            self.show_toast("This sticker is still downloading.".to_string(), true);
            return;
        }
        let path = self.media_dir().join(&sticker.file_name);
        if !path.exists() {
            self.show_toast(
                "This sticker file is missing. Sync stickers again.".to_string(),
                true,
            );
            return;
        }
        let local_id = next_local_id();
        let now = now_secs();
        let msg = Message {
            id: local_id.clone(),
            chat_id: chat_id.clone(),
            wa_id: String::new(),
            sender_id: "me".to_string(),
            sender_name: "You".to_string(),
            text: "Sticker".to_string(),
            timestamp: now,
            from_me: true,
            status: MessageStatus::Pending,
            kind: MediaKind::Sticker,
            media: None,
            media_path: sticker.file_name.clone(),
            reply_to_id: String::new(),
            reply_to_sender: String::new(),
            reply_to_text: String::new(),
            mentioned: false,
            reactions: Vec::new(),
            deleted: false,
            audio_path: String::new(),
        };
        if let Some(store) = &self.store {
            let _ = store.insert_message(&msg);
        }
        self.messages.entry(chat_id.clone()).or_default().push(msg);
        self.load_media_texture(&local_id, &sticker.file_name, MediaKind::Sticker);
        if let Some(chat) = self.chats.iter_mut().find(|c| c.id == chat_id) {
            chat.last_preview = preview_for(chat, true, "You", "Sticker");
            chat.last_time = now;
            chat.unread = 0;
            let updated = chat.clone();
            if let Some(store) = &self.store {
                let _ = store.save_chat(&updated);
            }
        }
        self.sticker_picker_open = false;
        self.scroll_to_bottom = true;
        self.sort_chats();
        match self.mode {
            Mode::Demo => self.mark_local_status(&local_id, MessageStatus::Sent),
            Mode::Live => {
                let mime = if sticker.payload.mime.is_empty() {
                    "image/webp".to_string()
                } else {
                    sticker.payload.mime.clone()
                };
                let sent = self.backend.as_ref().is_some_and(|backend| {
                    backend.send(BackendCommand::SendSticker {
                        chat_jid: chat.id.clone(),
                        local_id: local_id.clone(),
                        path: path.to_string_lossy().to_string(),
                        mime,
                    })
                });
                if !sent {
                    self.mark_local_status(&local_id, MessageStatus::Failed);
                    self.show_toast(
                        "The WhatsApp connection is not ready. Try again in a moment.".to_string(),
                        true,
                    );
                }
            }
            Mode::Onboarding => {}
        }
    }

    pub(super) fn send_document(&mut self, path: PathBuf) {
        let Some(chat_id) = self.selected.clone() else {
            return;
        };
        let Some(chat) = self.chats.iter().find(|chat| chat.id == chat_id).cloned() else {
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            self.show_toast("Could not read the selected file.".to_string(), true);
            return;
        };
        if bytes.is_empty() || bytes.len() > 64 * 1024 * 1024 {
            self.show_toast("Choose a file smaller than 64 MB.".to_string(), true);
            return;
        }
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("document")
            .to_string();
        let ext = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("bin")
            .to_ascii_lowercase();
        let mime = mime_for_path(&path);
        let caption = self.draft.trim_end().to_string();
        let local_id = next_local_id();
        let local_file = format!("{local_id}.{ext}");
        let media_dir = self.media_dir();
        let _ = std::fs::create_dir_all(&media_dir);
        if std::fs::write(media_dir.join(&local_file), &bytes).is_err() {
            self.show_toast("Could not save the document locally.".to_string(), true);
            return;
        }
        let text = if caption.trim().is_empty() {
            format!("Document: {file_name}")
        } else {
            caption.clone()
        };
        let now = now_secs();
        let msg = Message {
            id: local_id.clone(),
            chat_id: chat_id.clone(),
            wa_id: String::new(),
            sender_id: "me".to_string(),
            sender_name: "You".to_string(),
            text: text.clone(),
            timestamp: now,
            from_me: true,
            status: MessageStatus::Pending,
            kind: MediaKind::Document,
            media: None,
            media_path: local_file,
            reply_to_id: String::new(),
            reply_to_sender: String::new(),
            reply_to_text: String::new(),
            mentioned: false,
            reactions: Vec::new(),
            deleted: false,
            audio_path: String::new(),
        };
        if let Some(store) = &self.store {
            let _ = store.insert_message(&msg);
        }
        self.messages.entry(chat_id.clone()).or_default().push(msg);
        if let Some(chat) = self.chats.iter_mut().find(|c| c.id == chat_id) {
            chat.last_preview = preview_for(chat, true, "You", &text);
            chat.last_time = now;
            chat.unread = 0;
            let updated = chat.clone();
            if let Some(store) = &self.store {
                let _ = store.save_chat(&updated);
            }
        }
        self.draft.clear();
        self.drafts.remove(&chat_id);
        self.emoji_open = false;
        self.attach_open = false;
        self.scroll_to_bottom = true;
        self.sort_chats();
        match self.mode {
            Mode::Demo => self.mark_local_status(&local_id, MessageStatus::Sent),
            Mode::Live => {
                let sent = self.backend.as_ref().is_some_and(|backend| {
                    backend.send(BackendCommand::SendDocument {
                        chat_jid: chat.id.clone(),
                        local_id: local_id.clone(),
                        path: path.to_string_lossy().to_string(),
                        mime,
                        file_name,
                        caption: if caption.trim().is_empty() {
                            String::new()
                        } else {
                            caption
                        },
                    })
                });
                if !sent {
                    self.mark_local_status(&local_id, MessageStatus::Failed);
                    self.show_toast(
                        "The WhatsApp connection is not ready. Try again in a moment.".to_string(),
                        true,
                    );
                }
            }
            Mode::Onboarding => {}
        }
    }

    pub(super) fn save_media(&mut self, key: &str, kind: MediaKind) {
        let Some(chat_id) = self.selected.clone() else {
            return;
        };
        let Some(msg) = self
            .messages
            .get(&chat_id)
            .and_then(|msgs| {
                msgs.iter()
                    .find(|m| (!m.wa_id.is_empty() && m.wa_id == key) || m.id == key)
            })
            .cloned()
        else {
            return;
        };
        if msg.media_path.is_empty() {
            self.show_toast("Download the media first.".to_string(), true);
            return;
        }
        let src = self.media_dir().join(&msg.media_path);
        if !src.exists() {
            self.show_toast("The media file is missing.".to_string(), true);
            return;
        }
        let base = directories::UserDirs::new()
            .and_then(|dirs| {
                dirs.picture_dir()
                    .map(PathBuf::from)
                    .or_else(|| dirs.download_dir().map(PathBuf::from))
            })
            .unwrap_or_else(|| self.data_dir.clone());
        let dir = base.join("RustWA");
        if std::fs::create_dir_all(&dir).is_err() {
            self.show_toast("Could not create the save folder.".to_string(), true);
            return;
        }
        let ext =
            src.extension()
                .and_then(|e| e.to_str())
                .unwrap_or(if kind == MediaKind::Sticker {
                    "webp"
                } else {
                    "jpg"
                });
        let prefix = if kind == MediaKind::Sticker {
            "sticker"
        } else {
            "photo"
        };
        let dest = dir.join(format!("RustWA-{prefix}-{}.{ext}", now_secs()));
        if std::fs::copy(&src, &dest).is_err() {
            self.show_toast("Could not save the file.".to_string(), true);
            return;
        }
        if kind == MediaKind::Sticker {
            let filehash = format!("local:{key}");
            if !self
                .favorite_stickers
                .iter()
                .any(|s| s.filehash == filehash)
            {
                let mut payload = MediaPayload::default();
                payload.mime = msg
                    .media
                    .as_ref()
                    .map(|m| m.mime.clone())
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| "image/webp".to_string());
                payload.audio = msg.media.as_ref().and_then(|m| m.audio.clone());
                let sticker = FavoriteSticker {
                    filehash: filehash.clone(),
                    payload,
                    file_name: msg.media_path.clone(),
                };
                if let Some(store) = &self.store {
                    let _ = store.save_favorite_sticker(&sticker);
                }
                self.favorite_stickers.push(sticker);
                self.load_sticker_texture(&filehash, &msg.media_path);
            }
        }
        self.show_toast(format!("Saved to {}", dest.display()), false);
    }

    pub(super) fn play_sticker_audio(&mut self, key: &str) {
        let Some(chat_id) = self.selected.clone() else {
            return;
        };
        let Some(msg) = self
            .messages
            .get(&chat_id)
            .and_then(|msgs| {
                msgs.iter()
                    .find(|m| (!m.wa_id.is_empty() && m.wa_id == key) || m.id == key)
            })
            .cloned()
        else {
            return;
        };
        let audio_key = format!("{key}:audio");
        if !msg.audio_path.is_empty() {
            self.play_voice(&audio_key, &msg.audio_path);
            return;
        }
        let Some(audio) = msg.media.as_ref().and_then(|m| m.audio.as_deref()).cloned() else {
            return;
        };
        if audio.direct_path.is_empty() || self.mode != Mode::Live {
            return;
        }
        self.pending_voice_play = Some(audio_key);
        if let Some(backend) = &self.backend {
            backend.send(BackendCommand::DownloadStickerAudio {
                chat_id,
                wa_id: key.to_string(),
                payload: audio,
            });
        }
    }

    pub(super) fn send_reaction(&mut self, key: &str, emoji: &str) {
        let Some(chat_id) = self.selected.clone() else {
            return;
        };
        let Some(chat) = self.chats.iter().find(|chat| chat.id == chat_id).cloned() else {
            return;
        };
        let Some(msg) = self
            .messages
            .get(&chat_id)
            .and_then(|msgs| {
                msgs.iter()
                    .find(|m| (!m.wa_id.is_empty() && m.wa_id == key) || m.id == key)
            })
            .cloned()
        else {
            return;
        };
        let existing = msg
            .reactions
            .iter()
            .find(|(sender, _)| sender == "me")
            .map(|(_, emoji)| emoji.clone());
        let new_emoji = if existing.as_deref() == Some(emoji) {
            ""
        } else {
            emoji
        };
        let mut reactions = msg.reactions.clone();
        reactions.retain(|(sender, _)| sender != "me");
        if !new_emoji.is_empty() {
            reactions.push(("me".to_string(), new_emoji.to_string()));
        }
        let msg_wa_id = if msg.wa_id.is_empty() {
            msg.id.clone()
        } else {
            msg.wa_id.clone()
        };
        if let Some(msgs) = self.messages.get_mut(&chat_id) {
            if let Some(target) = msgs.iter_mut().find(|m| m.id == msg.id) {
                target.reactions = reactions.clone();
            }
        }
        if let Some(store) = &self.store {
            let _ = store.set_reactions(&msg_wa_id, &reactions);
        }
        if !msg.wa_id.is_empty() && self.mode == Mode::Live {
            let target_sender = if msg.from_me {
                self.self_jid
                    .clone()
                    .unwrap_or_else(|| msg.sender_id.clone())
            } else {
                msg.sender_id.clone()
            };
            if let Some(backend) = &self.backend {
                backend.send(BackendCommand::SendReaction {
                    chat_jid: chat.id.clone(),
                    target_wa_id: msg.wa_id.clone(),
                    target_sender,
                    from_me: msg.from_me,
                    is_group: chat.is_group,
                    emoji: new_emoji.to_string(),
                });
            }
        }
    }

    pub(super) fn delete_message_local(&mut self, key: &str) {
        let Some(chat_id) = self.selected.clone() else {
            return;
        };
        let Some(msgs) = self.messages.get_mut(&chat_id) else {
            return;
        };
        let Some(index) = msgs
            .iter()
            .position(|m| (!m.wa_id.is_empty() && m.wa_id == key) || m.id == key)
        else {
            return;
        };
        let removed = msgs.remove(index);
        if let Some(store) = &self.store {
            let _ = store.delete_message_local(&removed.id);
        }
        if !removed.from_me {
            if let Some(chat) = self.chats.iter_mut().find(|c| c.id == chat_id) {
                chat.unread = chat.unread.saturating_sub(1);
                let updated = chat.clone();
                if let Some(store) = &self.store {
                    let _ = store.save_chat(&updated);
                }
            }
        }
        self.refresh_chat_after_delete(&chat_id);
        self.media_textures.remove(key);
        self.animated_stickers.remove(key);
        self.show_toast("Message deleted for you".to_string(), false);
    }

    pub(super) fn delete_message_everyone(&mut self, key: &str) {
        let Some(chat_id) = self.selected.clone() else {
            return;
        };
        let Some(chat) = self.chats.iter().find(|chat| chat.id == chat_id).cloned() else {
            return;
        };
        let Some(msg) = self
            .messages
            .get(&chat_id)
            .and_then(|msgs| {
                msgs.iter()
                    .find(|m| (!m.wa_id.is_empty() && m.wa_id == key) || m.id == key)
            })
            .cloned()
        else {
            return;
        };
        if msg.wa_id.is_empty() {
            self.delete_message_local(key);
            return;
        }
        self.apply_revoked(&chat_id, &msg.wa_id, false);
        if self.mode == Mode::Live {
            let target_sender = if msg.from_me {
                self.self_jid
                    .clone()
                    .unwrap_or_else(|| msg.sender_id.clone())
            } else {
                msg.sender_id.clone()
            };
            if let Some(backend) = &self.backend {
                backend.send(BackendCommand::Revoke {
                    chat_jid: chat.id.clone(),
                    target_wa_id: msg.wa_id.clone(),
                    target_sender,
                    from_me: msg.from_me,
                    is_group: chat.is_group,
                });
            }
        }
        self.show_toast("Message deleted for everyone".to_string(), false);
    }

    fn refresh_chat_after_delete(&mut self, chat_id: &str) {
        let Some(chat) = self.chats.iter_mut().find(|chat| chat.id == chat_id) else {
            return;
        };
        if let Some(msgs) = self.messages.get(chat_id) {
            if let Some(last) = msgs.last() {
                chat.last_time = last.timestamp;
                chat.last_preview = preview_for(chat, last.from_me, &last.sender_name, &last.text);
            } else {
                chat.last_preview = "No messages yet".to_string();
            }
            let updated = chat.clone();
            if let Some(store) = &self.store {
                let _ = store.save_chat(&updated);
            }
        }
        self.sort_chats();
    }

    fn apply_revoked(&mut self, chat_id: &str, wa_id: &str, incoming: bool) {
        if let Some(store) = &self.store {
            let _ = store.mark_message_deleted(wa_id);
        }
        let Some(msgs) = self.messages.get_mut(chat_id) else {
            if incoming {
                if let Some(chat) = self.chats.iter_mut().find(|c| c.id == chat_id) {
                    chat.unread = chat.unread.saturating_sub(1);
                    let updated = chat.clone();
                    if let Some(store) = &self.store {
                        let _ = store.save_chat(&updated);
                    }
                }
            }
            return;
        };
        let Some(index) = msgs.iter().position(|m| m.wa_id == wa_id) else {
            return;
        };
        let was_last = index + 1 == msgs.len();
        let from_me = msgs[index].from_me;
        {
            let msg = &mut msgs[index];
            msg.deleted = true;
            msg.text = "This message was deleted".to_string();
            msg.kind = MediaKind::Text;
            msg.media = None;
            msg.media_path.clear();
            msg.audio_path.clear();
            msg.reactions.clear();
        }
        self.media_textures.remove(wa_id);
        self.animated_stickers.remove(wa_id);
        if incoming && !from_me {
            if let Some(chat) = self.chats.iter_mut().find(|c| c.id == chat_id) {
                chat.unread = chat.unread.saturating_sub(1);
                let updated = chat.clone();
                if let Some(store) = &self.store {
                    let _ = store.save_chat(&updated);
                }
            }
        }
        if was_last {
            self.refresh_chat_after_delete(chat_id);
        }
    }

    pub(super) fn update_typing(&mut self, typing: bool) {
        if self.mode != Mode::Live || self.connection != ConnectionState::Connected {
            return;
        }
        let Some(chat_id) = self.selected.clone() else {
            return;
        };
        if self.typing_sent.as_ref() == Some(&(chat_id.clone(), typing)) {
            return;
        }
        self.typing_sent = Some((chat_id.clone(), typing));
        self.typing_sent_at = Instant::now();
        if let Some(backend) = &self.backend {
            backend.send(BackendCommand::SendTyping {
                chat_jid: chat_id,
                typing,
            });
        }
    }

    pub(super) fn create_group(&mut self) {
        let subject = self.new_group_name.trim().to_string();
        if subject.is_empty() {
            self.new_group_error = Some("Enter a group name.".to_string());
            return;
        }
        let phones: Vec<String> = self
            .new_group_phones
            .split(|c: char| c == ',' || c == ';' || c == '\n' || c == ' ')
            .map(|part| part.trim().to_string())
            .filter(|part| part.chars().filter(|c| c.is_ascii_digit()).count() >= 7)
            .collect();
        if phones.is_empty() {
            self.new_group_error = Some("Add at least one member phone number.".to_string());
            return;
        }
        self.new_group_error = None;
        match self.mode {
            Mode::Live => {
                if self.connection != ConnectionState::Connected {
                    self.new_group_error = Some("Connect to WhatsApp first.".to_string());
                    return;
                }
                let sent = self.backend.as_ref().is_some_and(|backend| {
                    backend.send(BackendCommand::CreateGroup {
                        subject: subject.clone(),
                        participants: phones,
                    })
                });
                if sent {
                    self.creating_group = true;
                } else {
                    self.new_group_error =
                        Some("The WhatsApp connection is not ready.".to_string());
                }
            }
            Mode::Demo => {
                let id = format!("demo:group:{}", now_secs());
                let mut chat = Chat::new(id.clone(), subject, String::new(), true);
                chat.last_preview = "No messages yet".to_string();
                chat.last_time = now_secs();
                if let Some(store) = &self.store {
                    let _ = store.save_chat(&chat);
                }
                self.chats.push(chat);
                self.sort_chats();
                self.finish_group_created(id, self.new_group_name.trim().to_string());
            }
            Mode::Onboarding => {}
        }
    }

    fn finish_group_created(&mut self, chat_id: String, subject: String) {
        self.creating_group = false;
        self.group_dialog_open = false;
        self.new_group_name.clear();
        self.new_group_phones.clear();
        self.new_group_error = None;
        if !self.chats.iter().any(|chat| chat.id == chat_id) {
            let mut chat = Chat::new(chat_id.clone(), subject, String::new(), true);
            chat.last_preview = "No messages yet".to_string();
            chat.last_time = now_secs();
            if let Some(store) = &self.store {
                let _ = store.save_chat(&chat);
            }
            self.chats.push(chat);
            self.sort_chats();
        }
        self.open_chat(&chat_id);
        if self.mode == Mode::Live {
            self.refresh_chat_contact(&chat_id, true);
        }
        self.show_toast("Group created".to_string(), false);
    }

    pub(super) fn active_sticker_texture(&self, key: &str) -> Option<TextureHandle> {
        if let Some(animated) = self.animated_stickers.get(key) {
            return Some(animated.current_frame().clone());
        }
        self.media_textures.get(key).cloned()
    }

    fn mark_chat_read_backend(&mut self, chat_id: &str, only_wa_id: Option<&str>) {
        if self.mode != Mode::Live || self.connection != ConnectionState::Connected {
            return;
        }
        let Some(msgs) = self.messages.get(chat_id) else {
            return;
        };
        let items: Vec<(String, String)> = msgs
            .iter()
            .rev()
            .filter(|m| {
                !m.from_me
                    && !m.wa_id.is_empty()
                    && !self.marked_read.contains(&m.wa_id)
                    && only_wa_id.is_none_or(|wa_id| m.wa_id == wa_id)
            })
            .take(50)
            .map(|m| (m.wa_id.clone(), m.sender_id.clone()))
            .collect();
        if items.is_empty() {
            return;
        }
        for (wa_id, _) in &items {
            self.marked_read.insert(wa_id.clone());
        }
        let is_group = self
            .chats
            .iter()
            .find(|chat| chat.id == chat_id)
            .is_some_and(|chat| chat.is_group);
        if let Some(backend) = &self.backend {
            backend.send(BackendCommand::MarkRead {
                chat_jid: chat_id.to_string(),
                is_group,
                items,
            });
        }
    }

    pub(super) fn toggle_pin(&mut self, chat_id: &str) {
        if let Some(chat) = self.chats.iter_mut().find(|chat| chat.id == chat_id) {
            chat.pinned = !chat.pinned;
            let chat = chat.clone();
            if let Some(store) = &self.store {
                let _ = store.save_chat(&chat);
            }
            let label = if chat.pinned {
                "Chat pinned"
            } else {
                "Chat unpinned"
            };
            self.sort_chats();
            self.show_toast(label.to_string(), false);
        }
    }

    pub(super) fn toggle_archive(&mut self, chat_id: &str) {
        let mut archived = false;
        if let Some(chat) = self.chats.iter_mut().find(|chat| chat.id == chat_id) {
            chat.archived = !chat.archived;
            archived = chat.archived;
            let chat = chat.clone();
            if let Some(store) = &self.store {
                let _ = store.save_chat(&chat);
            }
        }
        let label = if archived {
            "Chat archived"
        } else {
            "Chat moved back to inbox"
        };
        self.show_toast(label.to_string(), false);
    }

    pub(super) fn set_read(&mut self, chat_id: &str, unread: u32) {
        if let Some(chat) = self.chats.iter_mut().find(|chat| chat.id == chat_id) {
            chat.unread = unread;
            let chat = chat.clone();
            if let Some(store) = &self.store {
                let _ = store.save_chat(&chat);
            }
        }
    }

    pub(super) fn toggle_theme(&mut self) {
        self.dark = !self.dark;
        let value = if self.dark { "dark" } else { "light" };
        let _ = self.config_store.set_setting("theme", value);
        let ctx = self.egui_ctx.clone();
        self.apply_visuals(&ctx);
        ctx.request_repaint();
    }
    pub(super) fn is_chat_blocked(&self, chat_id: &str) -> bool {
        let component = self.alias_component(chat_id);
        component.iter().any(|jid| self.blocked.contains(jid)) || self.blocked.contains(chat_id)
    }

    pub(super) fn toggle_block_chat(&mut self, chat_id: &str) {
        if self.mode != Mode::Live {
            self.show_toast(
                "Blocking is available only in WhatsApp chats.".to_string(),
                true,
            );
            return;
        }
        let block = !self.is_chat_blocked(chat_id);
        let sent = self.backend.as_ref().is_some_and(|backend| {
            backend.send(BackendCommand::BlockContact {
                chat_jid: chat_id.to_string(),
                block,
            })
        });
        if sent {
            self.show_toast(
                if block {
                    "Blocking contact…".to_string()
                } else {
                    "Unblocking contact…".to_string()
                },
                false,
            );
        } else {
            self.show_toast("WhatsApp is not connected.".to_string(), true);
        }
    }

    pub(super) fn toggle_mute_chat(&mut self, chat_id: &str) {
        if let Some(chat) = self.chats.iter_mut().find(|c| c.id == chat_id) {
            chat.muted = !chat.muted;
            let chat = chat.clone();
            if let Some(store) = &self.store {
                let _ = store.save_chat(&chat);
            }
            let label = if chat.muted {
                "Chat muted"
            } else {
                "Chat unmuted"
            };
            self.show_toast(label.to_string(), false);
        }
    }
    pub(super) fn set_accent(&mut self, accent: u8) {
        self.accent = accent.min(5);
        let _ = self
            .config_store
            .set_setting("accent", &self.accent.to_string());
        self.apply_visuals(&self.egui_ctx.clone());
        self.egui_ctx.request_repaint();
    }

    pub(super) fn create_new_chat(&mut self) {
        let name = self.new_chat_name.trim().to_string();
        let phone_raw = self.new_chat_phone.trim().to_string();
        let digits: String = phone_raw.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.len() < 7 || digits.len() > 15 {
            self.new_chat_error =
                Some("Enter a valid phone number with country code (7 to 15 digits).".to_string());
            return;
        }
        let display_phone = format!("+{digits}");
        let display_name = if name.is_empty() {
            display_phone.clone()
        } else {
            name
        };
        let chat_id = match self.mode {
            Mode::Live => match phone_to_jid(&digits) {
                Some(jid) => jid,
                None => {
                    self.new_chat_error = Some("That phone number is not valid.".to_string());
                    return;
                }
            },
            Mode::Demo => format!("demo:new:{digits}"),
            Mode::Onboarding => return,
        };

        if let Some(existing) = self.chats.iter().find(|chat| chat.id == chat_id) {
            let id = existing.id.clone();
            self.new_chat_open = false;
            self.new_chat_name.clear();
            self.new_chat_phone.clear();
            self.new_chat_error = None;
            self.open_chat(&id);
            return;
        }

        let mut chat = Chat::new(chat_id.clone(), display_name, display_phone, false);
        chat.last_preview = "No messages yet".to_string();
        chat.last_time = now_secs();
        if let Some(store) = &self.store {
            let _ = store.save_chat(&chat);
        }
        self.chats.push(chat);
        self.sort_chats();
        self.new_chat_open = false;
        self.new_chat_name.clear();
        self.new_chat_phone.clear();
        self.new_chat_error = None;
        if self.mode == Mode::Demo && self.nav == NavTab::Archived {
            self.nav = NavTab::Chats;
        }
        self.search.clear();
        self.open_chat(&chat_id);
        if self.mode == Mode::Live {
            self.refresh_chat_contact(&chat_id, false);
        }
        self.show_toast("New chat created".to_string(), false);
    }

    pub(super) fn send_current(&mut self) {
        let Some(chat_id) = self.selected.clone() else {
            return;
        };
        let text = self.draft.trim_end().to_string();
        if text.trim().is_empty() {
            return;
        }
        let Some(chat) = self.chats.iter().find(|chat| chat.id == chat_id).cloned() else {
            return;
        };
        if let Some(edit_key) = self.editing_message.clone() {
            let wa_id = self
                .messages
                .get(&chat_id)
                .and_then(|msgs| {
                    msgs.iter()
                        .find(|m| (!m.wa_id.is_empty() && m.wa_id == edit_key) || m.id == edit_key)
                })
                .map(|m| {
                    if m.wa_id.is_empty() {
                        m.id.clone()
                    } else {
                        m.wa_id.clone()
                    }
                })
                .unwrap_or(edit_key.clone());
            if let Some(msgs) = self.messages.get_mut(&chat_id) {
                if let Some(msg) = msgs
                    .iter_mut()
                    .find(|m| (!m.wa_id.is_empty() && m.wa_id == edit_key) || m.id == edit_key)
                {
                    msg.text = text.clone();
                }
            }
            self.draft.clear();
            self.editing_message = None;
            self.reply_target = None;
            self.drafts.remove(&chat_id);
            self.emoji_open = false;
            self.scroll_to_bottom = true;
            self.update_typing(false);
            self.composer_focus = true;
            self.sort_chats();
            if self.mode == Mode::Live {
                if let Some(backend) = &self.backend {
                    backend.send(BackendCommand::EditText {
                        chat_jid: chat.id.clone(),
                        original_id: wa_id,
                        text,
                    });
                }
            }
            return;
        }
        let now = now_secs();
        let local_id = next_local_id();
        let reply = self.reply_target.clone();
        let msg = Message {
            id: local_id.clone(),
            chat_id: chat_id.clone(),
            wa_id: String::new(),
            sender_id: "me".to_string(),
            sender_name: "You".to_string(),
            text: text.clone(),
            timestamp: now,
            from_me: true,
            status: MessageStatus::Pending,
            kind: MediaKind::Text,
            media: None,
            media_path: String::new(),
            reply_to_id: reply.as_ref().map(|r| r.wa_id.clone()).unwrap_or_default(),
            reply_to_sender: reply
                .as_ref()
                .map(|r| r.sender_id.clone())
                .unwrap_or_default(),
            reply_to_text: reply.as_ref().map(|r| r.text.clone()).unwrap_or_default(),
            mentioned: false,
            reactions: Vec::new(),
            deleted: false,
            audio_path: String::new(),
        };
        if let Some(store) = &self.store {
            let _ = store.insert_message(&msg);
        }
        self.messages
            .entry(chat_id.clone())
            .or_default()
            .push(msg.clone());
        if let Some(chat) = self.chats.iter_mut().find(|c| c.id == chat_id) {
            chat.last_preview = preview_for(chat, true, "You", &text);
            chat.last_time = now;
            chat.unread = 0;
            let updated = chat.clone();
            if let Some(store) = &self.store {
                let _ = store.save_chat(&updated);
            }
        }
        self.draft.clear();
        self.reply_target = None;
        self.drafts.remove(&chat_id);
        self.emoji_open = false;
        self.scroll_to_bottom = true;
        self.update_typing(false);
        self.composer_focus = true;
        self.sort_chats();

        match self.mode {
            Mode::Demo => {
                self.mark_local_status(&local_id, MessageStatus::Sent);
                let queued = self.demo_queue.len() as u64;
                let reply_at = Instant::now() + Duration::from_millis(1250 + queued * 950);
                let typing_at = reply_at - Duration::from_millis(650);
                let turn = self.demo_turn;
                self.demo_turn += 1;
                self.demo_queue.push_back(DemoPending {
                    chat_id,
                    typing_at,
                    reply_at,
                    turn,
                });
            }
            Mode::Live => {
                let sent = self.backend.as_ref().is_some_and(|backend| {
                    backend.send(BackendCommand::SendText {
                        chat_jid: chat.id.clone(),
                        text,
                        local_id: local_id.clone(),
                        reply_to_id: reply.as_ref().map(|r| r.wa_id.clone()).unwrap_or_default(),
                        reply_to_sender: reply
                            .as_ref()
                            .map(|r| r.sender_id.clone())
                            .unwrap_or_default(),
                        reply_to_text: reply.as_ref().map(|r| r.text.clone()).unwrap_or_default(),
                    })
                });
                if !sent {
                    self.mark_local_status(&local_id, MessageStatus::Failed);
                    self.show_toast(
                        "The WhatsApp connection is not ready. Try again in a moment.".to_string(),
                        true,
                    );
                }
            }
            Mode::Onboarding => {}
        }
    }

    pub(super) fn mark_local_status(&mut self, local_id: &str, status: MessageStatus) {
        for msgs in self.messages.values_mut() {
            if let Some(msg) = msgs.iter_mut().find(|m| m.id == local_id) {
                msg.status = status;
                break;
            }
        }
        if let Some(store) = &self.store {
            let _ = store.mark_sent(local_id, None, status);
        }
    }

    // ----- contacts, avatars and sync status ---------------------------------------

    pub(super) fn contact_name_for(&self, jid: &str) -> Option<&str> {
        self.contact_names
            .get(jid)
            .map(|(name, _)| name.as_str())
            .filter(|name| !name.trim().is_empty())
    }

    pub(super) fn resolve_call_name(&self, jid: &str, fallback: &str) -> String {
        let canonical = self.canonical_chat_id(jid);
        let mut keys = vec![jid.to_string(), canonical.clone()];
        for (a, b) in &self.contact_aliases {
            if a == jid || b == jid || a == &canonical || b == &canonical {
                keys.push(a.clone());
                keys.push(b.clone());
            }
        }
        for key in &keys {
            if let Some(name) = self.contact_name_for(key) {
                return name.to_string();
            }
        }
        for chat in &self.chats {
            if keys.iter().any(|key| key == &chat.id) {
                let name = chat.name.trim();
                if !name.is_empty() && name != name_from_jid(&chat.id) && !is_phone_like(name) {
                    return name.to_string();
                }
            }
        }
        let fallback = fallback.trim();
        if !fallback.is_empty() && !is_phone_like(fallback) {
            return fallback.to_string();
        }
        name_from_jid(jid)
    }

    fn resolved_sender_name(&self, sender_id: &str, fallback: &str, from_me: bool) -> String {
        if from_me || fallback == "You" {
            return "You".to_string();
        }
        if let Some(name) = self.contact_name_for(sender_id) {
            return name.to_string();
        }
        let fallback = fallback.trim();
        if !fallback.is_empty() && !is_phone_like(fallback) {
            return fallback.to_string();
        }
        name_from_jid(sender_id)
    }

    fn resolved_chat_name(
        &self,
        chat_id: &str,
        is_group: bool,
        rec_name: Option<&str>,
        sender_name: &str,
    ) -> String {
        if let Some(name) = self.contact_name_for(chat_id) {
            return name.to_string();
        }
        if !is_group {
            if let Some(name) = rec_name
                .map(str::trim)
                .filter(|name| !name.is_empty() && !is_phone_like(name))
            {
                return name.to_string();
            }
            let sender_name = sender_name.trim();
            if !sender_name.is_empty() && sender_name != "You" && !is_phone_like(sender_name) {
                return sender_name.to_string();
            }
            return name_from_jid(chat_id);
        }
        rec_name
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| name_from_jid(chat_id))
    }

    fn upsert_contact_names(&mut self, records: Vec<ContactNameRecord>) {
        let mut affected: Vec<ContactRow> = Vec::new();
        for record in records {
            if record.name.trim().is_empty() || record.jids.is_empty() {
                continue;
            }
            match &self.store {
                Some(store) => {
                    match store.upsert_contact_name(&record.jids, &record.name, record.priority) {
                        Ok(rows) => affected.extend(rows),
                        Err(err) => eprintln!("RustWA: could not save contact name: {err}"),
                    }
                }
                None => {
                    for jid in &record.jids {
                        affected.push(ContactRow {
                            jid: jid.clone(),
                            name: record.name.trim().to_string(),
                            priority: record.priority,
                        });
                    }
                }
            }
        }
        self.apply_contact_rows(affected);
    }

    fn link_contact_aliases(&mut self, pairs: Vec<(String, String)>) {
        for pair in &pairs {
            if !self.contact_aliases.contains(pair) {
                self.contact_aliases.push(pair.clone());
            }
        }
        let rows = match &self.store {
            Some(store) => store.link_contact_aliases(&pairs).unwrap_or_else(|err| {
                eprintln!("RustWA: could not link contact aliases: {err}");
                Vec::new()
            }),
            None => Vec::new(),
        };
        self.apply_contact_rows(rows);
        self.merge_duplicate_chats();
    }

    fn apply_contact_rows(&mut self, rows: Vec<ContactRow>) {
        if rows.is_empty() {
            return;
        }
        let mut changed_chats = false;
        for row in &rows {
            if row.name.trim().is_empty() {
                continue;
            }
            let replace = self
                .contact_names
                .get(&row.jid)
                .is_none_or(|(_, priority)| row.priority >= *priority);
            if replace {
                self.contact_names
                    .insert(row.jid.clone(), (row.name.clone(), row.priority));
            }
            // Direct chats take the contact name. Group names stay as they are.
            if let Some(chat) = self
                .chats
                .iter_mut()
                .find(|chat| chat.id == row.jid && !chat.is_group)
            {
                if chat.name != row.name {
                    chat.name = row.name.clone();
                    let updated = chat.clone();
                    if let Some(store) = &self.store {
                        let _ = store.save_chat(&updated);
                    }
                    changed_chats = true;
                }
            }
            // Update group previews that still start with this sender's number.
            let preview_prefix = format!("{}:", phone_from_jid(&row.jid));
            if preview_prefix.len() > 1 {
                for chat in self.chats.iter_mut() {
                    if !chat.is_group || !chat.last_preview.starts_with(&preview_prefix) {
                        continue;
                    }
                    let rest = chat.last_preview[preview_prefix.len()..]
                        .trim_start()
                        .to_string();
                    chat.last_preview = format!("{}: {}", first_name(&row.name), rest);
                    let updated = chat.clone();
                    if let Some(store) = &self.store {
                        let _ = store.save_chat(&updated);
                    }
                    changed_chats = true;
                }
            }
            // Update sender labels in already loaded messages.
            for msgs in self.messages.values_mut() {
                for msg in msgs.iter_mut() {
                    if !msg.from_me && msg.sender_id == row.jid {
                        msg.sender_name = row.name.clone();
                    }
                }
            }
            if let Some(store) = &self.store {
                let _ = store.update_sender_name(&row.jid, &row.name);
            }
        }
        if changed_chats {
            self.sort_chats();
        }
        self.merge_duplicate_chats();
    }

    fn refresh_contacts_backend(&mut self) {
        if self.mode != Mode::Live || self.connection != ConnectionState::Connected {
            return;
        }
        let chats: Vec<RefreshChat> = self
            .chats
            .iter()
            .map(|chat| RefreshChat {
                chat_id: chat.id.clone(),
                is_group: chat.is_group,
                needs_avatar: !self.avatars.contains_key(&chat.id),
            })
            .collect();
        if let Some(backend) = &self.backend {
            if !chats.is_empty() {
                backend.send(BackendCommand::RefreshContacts { chats });
            }
        }
    }

    fn refresh_chat_contact(&mut self, chat_id: &str, is_group: bool) {
        if self.mode != Mode::Live || self.connection != ConnectionState::Connected {
            return;
        }
        if let Some(backend) = &self.backend {
            backend.send(BackendCommand::RefreshContacts {
                chats: vec![RefreshChat {
                    chat_id: chat_id.to_string(),
                    is_group,
                    needs_avatar: !self.avatars.contains_key(chat_id),
                }],
            });
        }
    }

    fn avatars_dir(&self) -> PathBuf {
        self.data_dir.join("avatars")
    }

    fn load_cached_avatars(&mut self) {
        self.avatars.clear();
        let Some(store) = &self.store else {
            return;
        };
        let dir = self.avatars_dir();
        for chat in &self.chats {
            let Ok(Some(file)) = store.avatar_file(&chat.id) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(dir.join(&file)) else {
                continue;
            };
            let Some(image) = ui::decode_avatar(&bytes) else {
                continue;
            };
            let texture = self.egui_ctx.load_texture(
                format!("avatar-{}", chat.id),
                image,
                egui::TextureOptions::LINEAR,
            );
            self.avatars.insert(chat.id.clone(), texture);
        }
    }

    fn store_avatar(&mut self, chat_id: &str, bytes: Vec<u8>) {
        let Some(image) = ui::decode_avatar(&bytes) else {
            return;
        };
        let dir = self.avatars_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let file = avatar_file_name(chat_id);
        if std::fs::write(dir.join(&file), &bytes).is_err() {
            return;
        }
        if let Some(store) = &self.store {
            let _ = store.save_avatar(chat_id, &file, "");
        }
        let texture = self.egui_ctx.load_texture(
            format!("avatar-{}", chat_id),
            image,
            egui::TextureOptions::LINEAR,
        );
        self.avatars.insert(chat_id.to_string(), texture);
    }

    fn remove_avatar(&mut self, chat_id: &str) {
        self.avatars.remove(chat_id);
        if let Some(store) = &self.store {
            if let Ok(Some(file)) = store.avatar_file(chat_id) {
                let _ = std::fs::remove_file(self.avatars_dir().join(file));
            }
            let _ = store.remove_avatar(chat_id);
        }
    }

    pub(super) fn finalize_history_sync(&mut self) {
        if !self.history_syncing || !self.pending_history.is_empty() {
            return;
        }
        self.history_syncing = false;
        self.history_progress = None;
        self.history_last = None;
        if let Some(id) = self.selected.clone() {
            let loaded = self
                .store
                .as_ref()
                .and_then(|store| store.load_messages(&id, 500).ok());
            if let Some(loaded) = loaded {
                self.messages.insert(id.clone(), loaded);
                self.prepare_chat_media(&id);
            }
        }
        self.refresh_contacts_backend();
    }

    fn process_pending_history(&mut self) {
        let mut budget = 350usize;
        while budget > 0 {
            let Some(front) = self.pending_history.front_mut() else {
                break;
            };
            if front.is_empty() {
                self.pending_history.pop_front();
                continue;
            }
            let take = front.len().min(budget);
            let chunk: Vec<IncomingRecord> = front.drain(0..take).collect();
            if front.is_empty() {
                self.pending_history.pop_front();
            }
            budget -= chunk.len();
            if self.mode == Mode::Live {
                self.ingest_history_batch(chunk);
            }
        }
        if !self.pending_history.is_empty() {
            self.history_last = Some(Instant::now());
            self.egui_ctx.request_repaint();
        } else if self.history_syncing && self.history_progress.is_some_and(|p| p >= 100) {
            self.finalize_history_sync();
            self.show_toast("Chat history synced".to_string(), false);
        }
    }

    // ----- incoming data ----------------------------------------------------------

    fn ingest_record(&mut self, rec: IncomingRecord) -> bool {
        if self.mode == Mode::Onboarding || rec.chat_id.is_empty() {
            return false;
        }
        let chat_id = rec.chat_id.clone();

        // The server echoes our own outgoing messages back. Match the echo to the
        // pending local row instead of showing the message twice.
        if rec.from_me && !rec.wa_id.is_empty() {
            if let Some(msgs) = self.messages.get_mut(&chat_id) {
                if let Some(existing) = msgs.iter_mut().find(|m| m.from_me && m.wa_id == rec.wa_id)
                {
                    if existing.status == MessageStatus::Pending {
                        existing.status = MessageStatus::Sent;
                    }
                    return false;
                }
                if let Some(local) = msgs.iter_mut().rev().find(|m| {
                    m.from_me
                        && m.wa_id.is_empty()
                        && m.text == rec.text
                        && (m.timestamp - rec.timestamp).abs() <= 120
                }) {
                    local.wa_id = rec.wa_id.clone();
                    local.status = MessageStatus::Sent;
                    if local.media.is_none() {
                        local.media = rec.media.clone();
                    }
                    if !local.media_path.is_empty() {
                        if let Some(texture) = self.media_textures.get(&local.id).cloned() {
                            self.media_textures
                                .entry(rec.wa_id.clone())
                                .or_insert(texture);
                        }
                        if let Some(animated) = self.animated_stickers.get(&local.id).cloned() {
                            self.animated_stickers
                                .entry(rec.wa_id.clone())
                                .or_insert(animated);
                        }
                    }
                    if let Some(store) = &self.store {
                        let _ = store.mark_sent(&local.id, Some(&rec.wa_id), MessageStatus::Sent);
                    }
                    return false;
                }
            }
            if let Some(store) = &self.store {
                if store.has_wa_id(&rec.wa_id).unwrap_or(false) {
                    let _ = store.update_status_by_wa(&rec.wa_id, MessageStatus::Sent);
                    return false;
                }
            }
        }

        let mut created_chat = false;
        let chat_index = match self.chats.iter().position(|chat| chat.id == chat_id) {
            Some(index) => index,
            None => {
                let is_group = rec.is_group || chat_id.ends_with("@g.us");
                let name = self.resolved_chat_name(
                    &chat_id,
                    is_group,
                    rec.chat_name.as_deref(),
                    &rec.sender_name,
                );
                let chat = Chat::new(chat_id.clone(), name, phone_from_jid(&chat_id), is_group);
                if let Some(store) = &self.store {
                    let _ = store.save_chat(&chat);
                }
                self.chats.push(chat);
                created_chat = true;
                self.chats.len() - 1
            }
        };

        // Contact names win for direct chats. Push names and history names can
        // improve a placeholder group title.
        let contact_name = self.contact_name_for(&chat_id).map(str::to_string);
        let history_name = rec
            .chat_name
            .as_ref()
            .filter(|name| !name.trim().is_empty() && !is_phone_like(name))
            .cloned();
        {
            let chat = &mut self.chats[chat_index];
            if let Some(name) = contact_name {
                if !chat.is_group {
                    chat.name = name;
                }
            } else if let Some(name) = history_name {
                let placeholder = chat.name == name_from_jid(&chat.id)
                    || chat.name == chat.phone
                    || chat.name.starts_with("Group ");
                if chat.name != name && (placeholder || !chat.is_group || rec.from_me) {
                    chat.name = name;
                }
            }
        }

        let sender_name = self.resolved_sender_name(&rec.sender_id, &rec.sender_name, rec.from_me);
        let msg = Message {
            id: if rec.wa_id.is_empty() {
                next_local_id()
            } else {
                rec.wa_id.clone()
            },
            chat_id: chat_id.clone(),
            wa_id: rec.wa_id.clone(),
            sender_id: rec.sender_id.clone(),
            sender_name: sender_name.clone(),
            text: rec.text.clone(),
            timestamp: rec.timestamp.max(1),
            from_me: rec.from_me,
            status: MessageStatus::Sent,
            kind: rec.kind,
            media: rec.media.clone(),
            media_path: String::new(),
            reply_to_id: rec.reply_to_id.clone(),
            reply_to_sender: rec.reply_to_sender.clone(),
            reply_to_text: rec.reply_to_text.clone(),
            mentioned: rec.mentioned,
            reactions: Vec::new(),
            deleted: false,
            audio_path: String::new(),
        };
        let inserted = match &self.store {
            Some(store) => store.insert_message(&msg).unwrap_or(true),
            None => true,
        };
        if !inserted {
            return false;
        }

        let is_selected = self.selected.as_deref() == Some(chat_id.as_str());
        let chat = &mut self.chats[chat_index];
        if msg.timestamp >= chat.last_time {
            chat.last_time = msg.timestamp;
            chat.last_preview = preview_for(chat, rec.from_me, &sender_name, &msg.text);
        }
        if !rec.from_me && !is_selected {
            chat.unread = chat.unread.saturating_add(1);
        }
        if is_selected && !rec.from_me {
            chat.unread = 0;
        }
        let chat_snapshot = chat.clone();
        if let Some(store) = &self.store {
            let _ = store.save_chat(&chat_snapshot);
        }

        if let Some(msgs) = self.messages.get_mut(&chat_id) {
            msgs.push(msg);
            if msgs.len() > 700 {
                let remove = msgs.len() - 500;
                msgs.drain(0..remove);
            }
        }
        if is_selected && !rec.from_me {
            self.scroll_to_bottom = true;
        }
        if !rec.from_me && self.selected.as_deref() != Some(chat_id.as_str()) {
            self.play_notification_sound();
        }
        self.sort_chats();
        if created_chat && self.mode == Mode::Live {
            let is_group = self
                .chats
                .iter()
                .any(|chat| chat.id == chat_id && chat.is_group);
            self.refresh_chat_contact(&chat_id, is_group);
        }
        true
    }

    /// Ingest a history-sync batch: create and save chats first (messages have a
    /// foreign key to chats), insert all messages in one transaction, then sort once.
    fn ingest_history_batch(&mut self, records: Vec<IncomingRecord>) -> usize {
        if self.mode != Mode::Live {
            return 0;
        }
        let mut candidates: Vec<(IncomingRecord, Message)> = Vec::with_capacity(records.len());
        for mut rec in records {
            if rec.chat_id.is_empty() {
                continue;
            }
            rec.chat_id = self.canonical_chat_id(&rec.chat_id);
            let sender_name =
                self.resolved_sender_name(&rec.sender_id, &rec.sender_name, rec.from_me);
            let msg = Message {
                id: if rec.wa_id.is_empty() {
                    next_local_id()
                } else {
                    rec.wa_id.clone()
                },
                chat_id: rec.chat_id.clone(),
                wa_id: rec.wa_id.clone(),
                sender_id: rec.sender_id.clone(),
                sender_name,
                text: rec.text.clone(),
                timestamp: rec.timestamp.max(1),
                from_me: rec.from_me,
                status: MessageStatus::Sent,
                kind: rec.kind,
                media: rec.media.clone(),
                media_path: String::new(),
                reply_to_id: rec.reply_to_id.clone(),
                reply_to_sender: rec.reply_to_sender.clone(),
                reply_to_text: rec.reply_to_text.clone(),
                mentioned: rec.mentioned,
                reactions: Vec::new(),
                deleted: false,
                audio_path: String::new(),
            };
            candidates.push((rec, msg));
        }
        if candidates.is_empty() {
            return 0;
        }

        // Step 1: every referenced chat must exist in SQLite before its messages.
        for (rec, _) in &candidates {
            if self.chats.iter().any(|chat| chat.id == rec.chat_id) {
                continue;
            }
            let is_group = rec.is_group || rec.chat_id.ends_with("@g.us");
            let name = self.resolved_chat_name(
                &rec.chat_id,
                is_group,
                rec.chat_name.as_deref(),
                &rec.sender_name,
            );
            let chat = Chat::new(
                rec.chat_id.clone(),
                name,
                phone_from_jid(&rec.chat_id),
                is_group,
            );
            if let Some(store) = &self.store {
                if let Err(err) = store.save_chat(&chat) {
                    eprintln!("RustWA: could not save history chat: {err}");
                }
            }
            self.chats.push(chat);
        }

        // Step 2: insert the messages in one transaction.
        let messages: Vec<Message> = candidates.iter().map(|(_, msg)| msg.clone()).collect();
        let flags = match &self.store {
            Some(store) => match store.insert_messages_batch(&messages) {
                Ok(flags) => flags,
                Err(err) => {
                    eprintln!("RustWA: history batch insert failed: {err}");
                    return 0;
                }
            },
            None => vec![true; messages.len()],
        };

        // Step 3: apply the inserted messages and update chat previews once per chat.
        let mut count = 0usize;
        let mut touched: Vec<usize> = Vec::new();
        for ((rec, msg), inserted) in candidates.into_iter().zip(flags) {
            if !inserted {
                continue;
            }
            count += 1;
            let Some(chat_index) = self.chats.iter().position(|chat| chat.id == rec.chat_id) else {
                continue;
            };
            let contact_name = self.contact_name_for(&rec.chat_id).map(str::to_string);
            let sender_name = msg.sender_name.clone();
            let chat = &mut self.chats[chat_index];
            if let Some(name) = contact_name {
                if !chat.is_group {
                    chat.name = name;
                }
            } else if let Some(name) = rec
                .chat_name
                .as_ref()
                .filter(|name| !name.trim().is_empty() && !is_phone_like(name))
            {
                let placeholder = chat.name == name_from_jid(&chat.id)
                    || chat.name == chat.phone
                    || chat.name.starts_with("Group ");
                if chat.name != *name && (placeholder || !chat.is_group) {
                    chat.name = name.clone();
                }
            }
            if (msg.timestamp > chat.last_time
                || (msg.timestamp == chat.last_time && chat.last_preview.is_empty()))
                && !(rec.from_me && msg.timestamp < chat.last_time)
            {
                chat.last_time = msg.timestamp;
                chat.last_preview = preview_for(chat, rec.from_me, &sender_name, &msg.text);
            }
            if !touched.contains(&chat_index) {
                touched.push(chat_index);
            }
            if let Some(msgs) = self.messages.get_mut(&rec.chat_id) {
                msgs.push(msg);
            }
        }
        // History batches can arrive newest-first; keep loaded chats chronological.
        for index in &touched {
            let chat_id = self.chats[*index].id.clone();
            if let Some(msgs) = self.messages.get_mut(&chat_id) {
                msgs.sort_by(|a, b| a.timestamp.cmp(&b.timestamp).then_with(|| a.id.cmp(&b.id)));
                if msgs.len() > 700 {
                    let remove = msgs.len() - 700;
                    msgs.drain(0..remove);
                }
            }
        }
        if let Some(store) = &self.store {
            for index in &touched {
                if let Some(chat) = self.chats.get(*index) {
                    let _ = store.save_chat(chat);
                }
            }
        }
        if count > 0 {
            self.sort_chats();
        }
        count
    }

    pub(super) fn handle_backend_event(&mut self, event: BackendEvent) {
        match event {
            BackendEvent::QrCode { code, expires_in } => {
                if self.mode != Mode::Live {
                    return;
                }
                self.qr = Some(QrState {
                    code,
                    expires_at: Instant::now() + Duration::from_secs(expires_in),
                    total_secs: expires_in.max(1),
                });
                self.connection = ConnectionState::WaitingForQr;
                self.connection_detail = "Scan the QR code with WhatsApp on your phone".to_string();
            }
            BackendEvent::Connected { self_jid } => {
                if self.mode != Mode::Live {
                    return;
                }
                self.connection = ConnectionState::Connected;
                self.connection_detail = "Connected · end-to-end encrypted".to_string();
                self.qr = None;
                if let Some(jid) = self_jid {
                    self.self_jid = Some(jid.clone());
                    if let Some(store) = &self.store {
                        let _ = store.set_setting("self_jid", &jid);
                    }
                }
                if let Some(store) = &self.store {
                    let _ = store.set_setting("linked", "1");
                }
                self.onboard_step = OnboardStep::Landing;
                self.show_toast("Connected to WhatsApp".to_string(), false);
                self.refresh_contacts_backend();
                self.sticker_resync_sent = false;
                self.load_favorite_stickers();
            }
            BackendEvent::Disconnected { reason } => {
                if self.mode != Mode::Live || reason == "Starting" {
                    return;
                }
                if self.connection == ConnectionState::Connected
                    || self.connection == ConnectionState::Connecting
                    || self.connection == ConnectionState::WaitingForQr
                {
                    self.connection = ConnectionState::Disconnected;
                    self.connection_detail = reason.clone();
                    self.qr = None;
                    self.history_syncing = false;
                    self.show_toast(format!("WhatsApp disconnected: {reason}"), true);
                }
            }
            BackendEvent::LoggedOut { reason: _reason } => {
                if let Some(store) = &self.store {
                    let _ = store.set_setting("linked", "0");
                }
                self.go_welcome();
                // Drop dead credentials so the next pairing starts a fresh QR session.
                self.clear_session_files();
                self.show_toast("This device was unlinked from WhatsApp.".to_string(), false);
            }
            BackendEvent::Error { message } => {
                if self.mode != Mode::Live {
                    return;
                }
                self.connection = ConnectionState::Failed;
                self.connection_detail = message.clone();
                self.qr = None;
                self.history_syncing = false;
                self.backend = None;
                self.show_toast(format!("WhatsApp error: {}", clip(&message, 150)), true);
            }
            BackendEvent::Incoming(mut record) => {
                if self.mode == Mode::Live {
                    let canonical = self.canonical_chat_id(&record.chat_id);
                    record.chat_id = canonical.clone();
                    let chat_id = canonical;
                    let wa_id = record.wa_id.clone();
                    let from_me = record.from_me;
                    let mentioned = record.mentioned;
                    let chat_name = self
                        .chats
                        .iter()
                        .find(|chat| chat.id == chat_id)
                        .map(|chat| chat.name.clone())
                        .unwrap_or_default();
                    let selected = self.selected.as_deref() == Some(chat_id.as_str());
                    self.ingest_record(record);
                    if mentioned && !from_me && !selected {
                        let name = if chat_name.is_empty() {
                            "a chat".to_string()
                        } else {
                            chat_name
                        };
                        self.show_toast(format!("You were mentioned in {name}"), false);
                    }
                    if selected && !from_me && !wa_id.is_empty() {
                        self.mark_chat_read_backend(&chat_id, Some(&wa_id));
                    }
                }
            }
            BackendEvent::History(records) => {
                if self.mode != Mode::Live {
                    return;
                }
                self.history_syncing = true;
                self.history_last = Some(Instant::now());
                if !self.history_notified {
                    self.history_notified = true;
                    self.show_toast("Syncing chats from your phone…".to_string(), false);
                }
                self.pending_history.push_back(records);
                self.egui_ctx.request_repaint();
            }
            BackendEvent::HistoryProgress { progress } => {
                if self.mode != Mode::Live {
                    return;
                }
                self.history_last = Some(Instant::now());
                self.history_progress = progress;
                if progress.is_some_and(|value| value >= 100) && self.pending_history.is_empty() {
                    self.finalize_history_sync();
                    self.show_toast("Chat history synced".to_string(), false);
                } else {
                    self.history_syncing = true;
                }
                self.egui_ctx.request_repaint_after(Duration::from_secs(8));
            }
            BackendEvent::ContactNames(records) => {
                if self.mode == Mode::Live {
                    self.upsert_contact_names(records);
                } else if self.mode == Mode::Demo {
                    // Demo contacts have fixed names; ignore backend names.
                }
            }
            BackendEvent::ContactAliases(pairs) => {
                if self.mode == Mode::Live {
                    self.link_contact_aliases(pairs);
                }
            }
            BackendEvent::Avatar { chat_id, bytes } => {
                if self.mode == Mode::Live {
                    self.store_avatar(&chat_id, bytes);
                }
            }
            BackendEvent::ContactAbout { chat_id, about } => {
                if self.mode == Mode::Live && !about.trim().is_empty() {
                    self.contact_about.insert(chat_id, about);
                }
            }
            BackendEvent::AvatarRemoved { chat_id } => {
                if self.mode == Mode::Live {
                    self.remove_avatar(&chat_id);
                }
            }
            BackendEvent::ContactsDone => {}
            BackendEvent::SendResult {
                local_id,
                wa_id,
                error,
            } => {
                if let Some(error) = error {
                    self.mark_local_status(&local_id, MessageStatus::Failed);
                    self.show_toast(format!("Message not sent: {}", clip(&error, 140)), true);
                } else {
                    for msgs in self.messages.values_mut() {
                        if let Some(msg) = msgs.iter_mut().find(|msg| msg.id == local_id) {
                            if let Some(wa_id) = &wa_id {
                                msg.wa_id = wa_id.clone();
                            }
                            msg.status = MessageStatus::Sent;
                            break;
                        }
                    }
                    if let Some(store) = &self.store {
                        let _ = store.mark_sent(&local_id, wa_id.as_deref(), MessageStatus::Sent);
                    }
                }
            }
            BackendEvent::MediaReady {
                chat_id: _,
                wa_id,
                file_name,
                audio_file,
            } => {
                if self.mode != Mode::Live {
                    return;
                }
                self.media_requested.remove(&wa_id);
                let mut kind = MediaKind::Text;
                let mut sticker_audio: Option<String> = None;
                for msgs in self.messages.values_mut() {
                    if let Some(msg) = msgs.iter_mut().find(|msg| msg.wa_id == wa_id) {
                        msg.media_path = file_name.clone();
                        kind = msg.kind;
                        if let Some(audio) = &audio_file {
                            if msg.kind == MediaKind::Sticker {
                                msg.audio_path = audio.clone();
                                sticker_audio = Some(audio.clone());
                            }
                        }
                    }
                }
                let status_kind = self
                    .statuses
                    .iter()
                    .find(|item| item.wa_id == wa_id)
                    .map(|item| item.kind);
                if let Some(status) = self.statuses.iter_mut().find(|item| item.wa_id == wa_id) {
                    status.media_path = file_name.clone();
                    if kind == MediaKind::Text {
                        if let Some(found) = status_kind {
                            kind = found;
                        }
                    }
                }
                if let Some(found) = status_kind {
                    if matches!(found, MediaKind::Image | MediaKind::Sticker) {
                        self.load_media_texture(&wa_id, &file_name, found);
                    }
                }
                if let Some(store) = &self.store {
                    let _ = store.update_media_path(&wa_id, &file_name);
                    if let Some(audio) = &sticker_audio {
                        let _ = store.update_audio_path(&wa_id, audio);
                    }
                }
                if matches!(kind, MediaKind::Image | MediaKind::Sticker) {
                    self.load_media_texture(&wa_id, &file_name, kind);
                }
                if kind == MediaKind::Voice
                    && self.pending_voice_play.as_deref() == Some(wa_id.as_str())
                {
                    self.pending_voice_play = None;
                    self.play_voice(&wa_id, &file_name);
                }
                if let Some(audio) = sticker_audio {
                    let audio_key = format!("{wa_id}:audio");
                    if self.pending_voice_play.as_deref() == Some(audio_key.as_str()) {
                        self.pending_voice_play = None;
                        self.play_voice(&audio_key, &audio);
                    }
                }
            }
            BackendEvent::MediaFailed {
                chat_id: _,
                wa_id,
                error,
            } => {
                self.media_requested.remove(&wa_id);
                if self.pending_voice_play.as_deref() == Some(wa_id.as_str()) {
                    self.pending_voice_play = None;
                }
                eprintln!("RustWA: media download failed for {wa_id}: {error}");
            }
            BackendEvent::Receipt {
                chat_id: _,
                wa_ids,
                status,
            } => {
                if self.mode != Mode::Live {
                    return;
                }
                for wa_id in wa_ids {
                    if let Some(store) = &self.store {
                        let _ = store.upgrade_status_by_wa(&wa_id, status);
                    }
                    for msgs in self.messages.values_mut() {
                        for msg in msgs.iter_mut() {
                            if msg.from_me
                                && msg.wa_id == wa_id
                                && status_rank(status) > status_rank(msg.status)
                            {
                                msg.status = status;
                            }
                        }
                    }
                }
            }
            BackendEvent::FavoriteSticker { filehash, payload } => {
                if self.mode != Mode::Live {
                    return;
                }
                let existing_file = self
                    .favorite_stickers
                    .iter()
                    .find(|sticker| sticker.filehash == filehash)
                    .map(|sticker| sticker.file_name.clone())
                    .unwrap_or_default();
                let file_name = if !existing_file.is_empty()
                    && self.media_dir().join(&existing_file).exists()
                {
                    existing_file
                } else {
                    String::new()
                };
                let sticker = FavoriteSticker {
                    filehash: filehash.clone(),
                    payload: payload.clone(),
                    file_name: file_name.clone(),
                };
                if let Some(store) = &self.store {
                    let _ = store.save_favorite_sticker(&sticker);
                }
                if let Some(slot) = self
                    .favorite_stickers
                    .iter_mut()
                    .find(|s| s.filehash == filehash)
                {
                    *slot = sticker;
                } else {
                    self.favorite_stickers.push(sticker);
                }
                if file_name.is_empty() {
                    self.request_sticker_download(&filehash, &payload);
                } else {
                    self.load_sticker_texture(&filehash, &file_name);
                }
            }
            BackendEvent::FavoriteStickerRemoved { filehash } => {
                if self.mode != Mode::Live {
                    return;
                }
                self.favorite_stickers
                    .retain(|sticker| sticker.filehash != filehash);
                self.sticker_textures.remove(&filehash);
                self.media_requested.remove(&format!("sticker:{filehash}"));
                if let Some(store) = &self.store {
                    let _ = store.remove_favorite_sticker(&filehash);
                }
            }
            BackendEvent::StickerReady {
                filehash,
                file_name,
            } => {
                if self.mode != Mode::Live {
                    return;
                }
                self.media_requested.remove(&format!("sticker:{filehash}"));
                if let Some(sticker) = self
                    .favorite_stickers
                    .iter_mut()
                    .find(|s| s.filehash == filehash)
                {
                    sticker.file_name = file_name.clone();
                }
                if let Some(store) = &self.store {
                    let _ = store.update_favorite_sticker_file(&filehash, &file_name);
                }
                self.load_sticker_texture(&filehash, &file_name);
            }
            BackendEvent::StickerFailed { filehash, error } => {
                self.media_requested.remove(&format!("sticker:{filehash}"));
                eprintln!("RustWA: sticker download failed for {filehash}: {error}");
            }
            BackendEvent::StickerAudioReady { wa_id, file_name } => {
                if self.mode != Mode::Live {
                    return;
                }
                for msgs in self.messages.values_mut() {
                    if let Some(msg) = msgs.iter_mut().find(|msg| msg.wa_id == wa_id) {
                        msg.audio_path = file_name.clone();
                    }
                }
                if let Some(store) = &self.store {
                    let _ = store.update_audio_path(&wa_id, &file_name);
                }
                let audio_key = format!("{wa_id}:audio");
                if self.pending_voice_play.as_deref() == Some(audio_key.as_str()) {
                    self.pending_voice_play = None;
                    self.play_voice(&audio_key, &file_name);
                }
            }
            BackendEvent::Reaction {
                chat_id,
                target_wa_id,
                sender_id,
                emoji,
            } => {
                if self.mode != Mode::Live {
                    return;
                }
                let sender = if sender_id.is_empty()
                    || self
                        .self_jid
                        .as_deref()
                        .is_some_and(|own| same_identity(own, &sender_id))
                {
                    "me".to_string()
                } else {
                    sender_id
                };
                let mut stored: Option<(String, Vec<(String, String)>)> = None;
                if let Some(msgs) = self.messages.get_mut(&chat_id) {
                    if let Some(msg) = msgs.iter_mut().find(|m| m.wa_id == target_wa_id) {
                        msg.reactions.retain(|(s, _)| s != &sender);
                        if !emoji.is_empty() {
                            msg.reactions.push((sender.clone(), emoji.clone()));
                        }
                        stored = Some((msg.wa_id.clone(), msg.reactions.clone()));
                    }
                }
                if let (Some((wa_id, reactions)), Some(store)) = (stored, &self.store) {
                    let _ = store.set_reactions(&wa_id, &reactions);
                }
            }
            BackendEvent::Revoked {
                chat_id,
                target_wa_id,
            } => {
                if self.mode != Mode::Live {
                    return;
                }
                self.apply_revoked(&chat_id, &target_wa_id, true);
            }
            BackendEvent::Typing {
                chat_id,
                sender_id: _,
                typing,
            } => {
                if self.mode != Mode::Live {
                    return;
                }
                if typing {
                    self.typing_chats
                        .insert(chat_id, Instant::now() + Duration::from_secs(6));
                    self.egui_ctx.request_repaint_after(Duration::from_secs(1));
                } else {
                    self.typing_chats.remove(&chat_id);
                }
            }
            BackendEvent::Presence { jid, online } => {
                if self.mode != Mode::Live {
                    return;
                }
                self.presence.insert(jid, online);
            }
            BackendEvent::GroupCreated { chat_id, subject } => {
                if self.mode == Mode::Live {
                    self.finish_group_created(chat_id, subject);
                }
            }
            BackendEvent::GroupFailed { error } => {
                self.creating_group = false;
                self.new_group_error = Some(error);
            }
            BackendEvent::GroupJoined { chat_id, pending } => {
                if !self.chats.iter().any(|chat| chat.id == chat_id) {
                    let mut chat = Chat::new(
                        chat_id.clone(),
                        name_from_jid(&chat_id),
                        String::new(),
                        true,
                    );
                    chat.last_preview = if pending {
                        "Membership request sent".to_string()
                    } else {
                        "Joined group".to_string()
                    };
                    chat.last_time = now_secs();
                    if let Some(store) = &self.store {
                        let _ = store.save_chat(&chat);
                    }
                    self.chats.push(chat);
                    self.sort_chats();
                }
                self.open_chat(&chat_id);
                if pending {
                    self.show_toast("Membership request sent".to_string(), false);
                } else {
                    self.show_toast("Joined group".to_string(), false);
                }
            }
            BackendEvent::GroupJoinFailed { error } => {
                self.show_toast(format!("Could not join group: {error}"), true);
            }
            BackendEvent::Blocklist { jids } => {
                if self.mode == Mode::Live {
                    self.blocked = jids.into_iter().collect();
                }
            }
            BackendEvent::BlockChanged { chat_id, blocked } => {
                if blocked {
                    self.blocked.insert(chat_id);
                    self.show_toast("Contact blocked".to_string(), false);
                } else {
                    let aliases = self.alias_component(&chat_id);
                    for jid in aliases {
                        self.blocked.remove(&jid);
                    }
                    self.blocked.remove(&chat_id);
                    self.show_toast("Contact unblocked".to_string(), false);
                }
                self.egui_ctx.request_repaint();
            }
            BackendEvent::BlockFailed { chat_id: _, error } => {
                self.show_toast(
                    format!("Could not update block status: {}", clip(&error, 140)),
                    true,
                );
            }
            BackendEvent::IncomingCall {
                call_id,
                from,
                from_name,
                is_video,
            } => {
                self.incoming_call = Some((call_id, from, from_name, is_video));
            }
            BackendEvent::CallConnected { call_id } => {
                self.active_call = Some(call_id);
                self.incoming_call = None;
            }
            BackendEvent::CallEnded { call_id, reason: _ } => {
                if self.active_call.as_deref() == Some(&call_id) {
                    self.active_call = None;
                }
                if self.incoming_call.as_ref().map(|c| c.0.as_str()) == Some(call_id.as_str()) {
                    self.incoming_call = None;
                }
                self.remote_video = None;
                self.remote_video_texture = None;
            }
            BackendEvent::CallFailed { call_id: _, error } => {
                self.call_error = Some(error);
            }
            BackendEvent::VideoReady { call_id: _, handle } => {
                self.remote_video = Some(handle);
            }
            BackendEvent::Pinned {
                chat_id,
                target_wa_id,
                pinned,
            } => {
                if self.mode == Mode::Live {
                    if pinned {
                        self.pinned.insert(chat_id, target_wa_id);
                    } else if self.pinned.get(&chat_id) == Some(&target_wa_id) {
                        self.pinned.remove(&chat_id);
                    }
                    self.egui_ctx.request_repaint();
                }
            }
            BackendEvent::PinFailed { chat_id: _, error } => {
                eprintln!("RustWA: pin failed: {error}");
                let text = self.tr("msg_pin_failed").to_string();
                self.show_toast(text, true);
            }
            BackendEvent::Status(record) => {
                if self.mode != Mode::Live {
                    return;
                }
                if self.statuses.iter().any(|item| item.wa_id == record.wa_id) {
                    return;
                }
                let sender_id = record.sender_id.clone();
                if sender_id.is_empty() {
                    return;
                }
                let sender_name =
                    self.resolved_sender_name(&sender_id, &record.sender_name, record.from_me);
                self.statuses.push(StatusItem {
                    wa_id: record.wa_id.clone(),
                    sender_id,
                    sender_name,
                    text: record.text.clone(),
                    timestamp: record.timestamp,
                    kind: record.kind,
                    media: record.media.clone(),
                    media_path: String::new(),
                });
                if self.statuses.len() > 300 {
                    let remove = self.statuses.len() - 300;
                    self.statuses.drain(0..remove);
                }
                self.egui_ctx.request_repaint();
            }
        }
    }

    pub(super) fn tick_demo(&mut self) {
        if self.demo_queue.is_empty() {
            self.typing_chat = None;
            return;
        }
        let now = Instant::now();
        while self
            .demo_queue
            .front()
            .is_some_and(|pending| now >= pending.reply_at)
        {
            let pending = self.demo_queue.pop_front().expect("queue is not empty");
            let Some(chat) = self
                .chats
                .iter()
                .find(|chat| chat.id == pending.chat_id)
                .cloned()
            else {
                continue;
            };
            let (sender, text) = demo::demo_reply(&chat, pending.turn);
            let record = IncomingRecord {
                chat_id: chat.id.clone(),
                chat_name: if chat.is_group {
                    None
                } else {
                    Some(chat.name.clone())
                },
                is_group: chat.is_group,
                wa_id: format!("demo-reply-{}", next_local_id()),
                sender_id: format!("demo:{sender}"),
                sender_name: sender,
                text,
                timestamp: now_secs(),
                from_me: false,
                kind: MediaKind::Text,
                media: None,
                reply_to_id: String::new(),
                reply_to_sender: String::new(),
                reply_to_text: String::new(),
                mentioned: false,
            };
            self.ingest_record(record);
            if self.selected.as_deref() == Some(chat.id.as_str()) {
                self.scroll_to_bottom = true;
            }
        }
        self.typing_chat = self
            .demo_queue
            .front()
            .filter(|pending| now >= pending.typing_at)
            .map(|pending| pending.chat_id.clone());
        self.egui_ctx
            .request_repaint_after(Duration::from_millis(70));
    }

    pub(super) fn show_toast(&mut self, text: String, error: bool) {
        self.toast = Some(Toast {
            text,
            created: Instant::now(),
            error,
        });
    }

    pub(super) fn request_unlink(&mut self) {
        if let Some(store) = &self.store {
            let _ = store.set_setting("linked", "0");
        }
        self.confirm_unlink = false;
        let sent = self
            .backend
            .as_ref()
            .is_some_and(|backend| backend.send(BackendCommand::Logout));
        if sent {
            self.show_toast("Unlinking this device…".to_string(), false);
        } else {
            self.go_welcome();
        }
    }
}

fn status_rank(status: MessageStatus) -> u8 {
    match status {
        MessageStatus::Pending => 0,
        MessageStatus::Sent => 1,
        MessageStatus::Delivered => 2,
        MessageStatus::Read => 3,
        MessageStatus::Failed => 1,
    }
}

impl eframe::App for RustwaApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Drain a bounded number of events per frame so a busy sync never freezes the UI.
        let mut drained = 0usize;
        while drained < 250 {
            match self.backend_rx.try_recv() {
                Ok(event) => {
                    self.handle_backend_event(event);
                    drained += 1;
                }
                Err(_) => break,
            }
        }
        if drained == 250 {
            ctx.request_repaint();
        }
        self.process_pending_history();
        self.tick_demo();
        self.poll_update();
        if let Some(key) = &self.playing_voice {
            if self.audio.is_playing(key) {
                ctx.request_repaint_after(Duration::from_millis(80));
            } else {
                self.playing_voice = None;
            }
        }
        if self.status_viewer.is_some() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        if self.history_syncing
            && self
                .history_last
                .is_some_and(|last| last.elapsed() > Duration::from_secs(8))
        {
            self.finalize_history_sync();
        }

        // Expire old toasts.
        if let Some(toast) = &self.toast {
            if toast.created.elapsed() > Duration::from_millis(4600) {
                self.toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
        }
        // Expire old typing indicators.
        if !self.typing_chats.is_empty() {
            let now = Instant::now();
            self.typing_chats.retain(|_, until| *until > now);
            ctx.request_repaint_after(Duration::from_millis(600));
        }
        // Repaint once a second while a QR countdown is visible.
        if self.qr.is_some() {
            ctx.request_repaint_after(Duration::from_secs(1));
        }

        if self.locked_now {
            self.render_lock_screen(ui);
        } else if self.mode == Mode::Onboarding {
            self.render_onboarding(ui);
        } else {
            self.render_main(ui);
            self.render_dialogs(&ctx);
            self.render_image_viewer(&ctx);
            self.render_status_viewer(&ctx);
        }
        self.render_toast(&ctx);
    }
}

impl RustwaApp {
    fn apply_visuals(&self, ctx: &Context) {
        let p = theme::palette(self.dark, self.accent);
        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.override_text_color = Some(p.text);
        visuals.panel_fill = p.bg;
        visuals.window_fill = p.panel;
        visuals.window_stroke = egui::Stroke::new(1.0, p.border);
        visuals.extreme_bg_color = p.input_bg;
        visuals.faint_bg_color = p.chip_bg;
        visuals.selection.bg_fill = p.accent;
        visuals.selection.stroke = egui::Stroke::new(1.0, p.on_accent);
        visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, p.text);
        visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, p.text);
        visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, p.heading);
        visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, p.heading);
        ctx.set_visuals(visuals);
    }
}

fn same_identity(a: &str, b: &str) -> bool {
    let ua = a
        .split('@')
        .next()
        .unwrap_or(a)
        .split(':')
        .next()
        .unwrap_or("");
    let ub = b
        .split('@')
        .next()
        .unwrap_or(b)
        .split(':')
        .next()
        .unwrap_or("");
    !ua.is_empty() && ua == ub
}

fn mime_for_path(path: &std::path::Path) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "zip" => "application/zip",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => "application/octet-stream",
    }
    .to_string()
}

fn is_phone_like(name: &str) -> bool {
    let trimmed = name.trim();
    trimmed.starts_with('+')
        && trimmed
            .chars()
            .skip(1)
            .all(|c| c.is_ascii_digit() || c == ' ')
}

fn avatar_file_name(chat_id: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in chat_id.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}.img")
}

fn preview_for(chat: &Chat, from_me: bool, sender_name: &str, text: &str) -> String {
    let clean = single_line(text);
    if chat.is_group && !from_me {
        format!("{}: {}", first_name(sender_name), clean)
    } else {
        clean
    }
}

fn single_line(text: &str) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() > 140 {
        let mut out: String = joined.chars().take(137).collect();
        out.push('…');
        out
    } else {
        joined
    }
}

fn first_name(name: &str) -> String {
    name.split_whitespace().next().unwrap_or(name).to_string()
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn test_app(name: &str) -> (RustwaApp, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("rustwa_app_test_{}_{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let config_store = Store::open(&dir.join("settings.db")).expect("open settings");
        let store = Store::open(&dir.join("chats.db")).expect("open chats");
        let (backend_tx, backend_rx) = mpsc::channel();
        let app = RustwaApp {
            dark: false,
            accent: 0,
            mode: Mode::Live,
            onboard_step: OnboardStep::Landing,
            data_dir: dir.clone(),
            config_store,
            store: Some(store),
            chats: Vec::new(),
            messages: HashMap::new(),
            selected: None,
            nav: NavTab::Chats,
            filter: ChatFilter::All,
            favorite_stickers: Vec::new(),
            sticker_textures: HashMap::new(),
            animated_stickers: HashMap::new(),
            sticker_picker_open: false,
            sticker_resync_sent: false,
            audio: crate::audio::AudioPlayer::new(),
            playing_voice: None,
            pending_voice_play: None,
            reply_target: None,
            editing_message: None,
            image_viewer: None,
            profile_open: None,
            paste_preview: None,
            incoming_call: None,
            active_call: None,
            call_error: None,
            remote_video: None,
            remote_video_texture: None,
            status_viewer: None,
            statuses: Vec::new(),
            presence: HashMap::new(),
            typing_chats: HashMap::new(),
            typing_sent: None,
            typing_sent_at: Instant::now(),
            attach_open: false,
            search: String::new(),
            draft: String::new(),
            drafts: HashMap::new(),
            emoji_open: false,
            chat_search_open: false,
            chat_search: String::new(),
            scroll_to_bottom: false,
            composer_focus: false,
            settings_open: false,
            new_chat_open: false,
            new_chat_name: String::new(),
            new_chat_phone: String::new(),
            new_chat_error: None,
            group_dialog_open: false,
            new_group_name: String::new(),
            new_group_phones: String::new(),
            new_group_error: None,
            creating_group: false,
            confirm_unlink: false,
            backend: None,
            backend_tx,
            backend_rx,
            egui_ctx: Context::default(),
            connection: ConnectionState::Idle,
            connection_detail: String::new(),
            qr: None,
            self_jid: None,
            demo_queue: VecDeque::new(),
            demo_turn: 0,
            typing_chat: None,
            toast: None,
            contact_names: HashMap::new(),
            contact_about: HashMap::new(),
            contact_aliases: Vec::new(),
            blocked: HashSet::new(),
            avatars: HashMap::new(),
            media_textures: HashMap::new(),
            media_requested: HashSet::new(),
            marked_read: HashSet::new(),
            pending_history: VecDeque::new(),
            history_syncing: false,
            history_progress: None,
            history_last: None,
            history_notified: false,
            lang: Lang::En,
            locked_now: false,
            lock_salt: String::new(),
            lock_hash: String::new(),
            lock_input: String::new(),
            lock_error: None,
            show_locked: false,
            locked_prompt_open: false,
            locked_prompt_input: String::new(),
            locked_prompt_error: None,
            pw_current: String::new(),
            pw_new: String::new(),
            pw_confirm: String::new(),
            pw_error: None,
            pinned: HashMap::new(),
            update_info: None,
            update_status: UpdateStatus::Idle,
            update_error: None,
            update_note: None,
            update_rx: None,
            update_announce: None,
            update_banner_dismissed: false,
            auto_update: false,
        };
        (app, dir)
    }

    fn history_record(
        chat_id: &str,
        chat_name: Option<&str>,
        is_group: bool,
        wa_id: &str,
        sender_id: &str,
        sender_name: &str,
        text: &str,
        timestamp: i64,
    ) -> IncomingRecord {
        IncomingRecord {
            chat_id: chat_id.to_string(),
            chat_name: chat_name.map(str::to_string),
            is_group,
            wa_id: wa_id.to_string(),
            sender_id: sender_id.to_string(),
            sender_name: sender_name.to_string(),
            text: text.to_string(),
            timestamp,
            from_me: false,
            kind: MediaKind::Text,
            media: None,
            reply_to_id: String::new(),
            reply_to_sender: String::new(),
            reply_to_text: String::new(),
            mentioned: false,
        }
    }

    #[test]
    fn history_creates_chats_before_messages_and_uses_contact_names() {
        let (mut app, dir) = test_app("history");
        app.handle_backend_event(BackendEvent::ContactAliases(vec![(
            "111@s.whatsapp.net".to_string(),
            "222@lid".to_string(),
        )]));
        app.handle_backend_event(BackendEvent::ContactNames(vec![ContactNameRecord {
            jids: vec!["111@s.whatsapp.net".to_string()],
            name: "Mario Rossi".to_string(),
            priority: 2,
        }]));

        let records = vec![
            history_record(
                "222@lid",
                Some("+39 111"),
                false,
                "wa-1",
                "111@s.whatsapp.net",
                "+39 111",
                "ciao",
                100,
            ),
            history_record(
                "team@g.us",
                Some("Calcetto"),
                true,
                "wa-2",
                "111@s.whatsapp.net",
                "+39 111",
                "goal",
                200,
            ),
            history_record(
                "333@s.whatsapp.net",
                Some("+39 333"),
                false,
                "wa-3",
                "333@s.whatsapp.net",
                "+39 333",
                "nuovo",
                300,
            ),
        ];
        assert_eq!(app.ingest_history_batch(records.clone()), 3);

        {
            let store = app.store.as_ref().expect("store");
            assert_eq!(
                store
                    .load_messages("222@lid", 50)
                    .expect("dm messages")
                    .len(),
                1
            );
            assert_eq!(
                store
                    .load_messages("team@g.us", 50)
                    .expect("group messages")
                    .len(),
                1
            );
            assert_eq!(
                store
                    .load_messages("333@s.whatsapp.net", 50)
                    .expect("new dm messages")
                    .len(),
                1
            );
            let group_messages = store
                .load_messages("team@g.us", 50)
                .expect("group messages");
            assert_eq!(group_messages[0].sender_name, "Mario Rossi");
        }

        let dm = app
            .chats
            .iter()
            .find(|chat| chat.id == "222@lid")
            .expect("dm chat");
        assert_eq!(dm.name, "Mario Rossi");
        let group = app
            .chats
            .iter()
            .find(|chat| chat.id == "team@g.us")
            .expect("group chat");
        assert_eq!(group.name, "Calcetto");
        assert_eq!(group.last_preview, "Mario: goal");
        let new_dm = app
            .chats
            .iter()
            .find(|chat| chat.id == "333@s.whatsapp.net")
            .expect("new dm");
        assert_eq!(new_dm.name, name_from_jid("333@s.whatsapp.net"));

        // Replaying the same history must not duplicate messages or chats.
        assert_eq!(app.ingest_history_batch(records), 0);
        assert_eq!(app.chats.len(), 3);
        let store = app.store.as_ref().expect("store");
        assert_eq!(
            store
                .load_messages("team@g.us", 50)
                .expect("group messages")
                .len(),
            1
        );
        drop(dir);
    }

    #[test]
    fn decode_avatar_masks_edges_to_a_circle() {
        let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 120, 40, 255]));
        let mut bytes = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .expect("encode png");
        let decoded = ui::decode_avatar(bytes.get_ref()).expect("decode avatar");
        assert_eq!(decoded.resolution(), [128, 128]);
        assert_eq!(decoded.pixels()[0].a(), 0, "corner must be transparent");
        let center = decoded.pixels()[64 * 128 + 64];
        assert_eq!(center.a(), 255, "center must be opaque");
        assert_eq!((center.r(), center.g(), center.b()), (200, 120, 40));
    }

    #[test]
    fn resolve_call_name_uses_contact_and_alias() {
        let (mut app, dir) = test_app("call-name");
        app.contact_names.insert(
            "123456789012345@lid".to_string(),
            ("Mario Rossi".to_string(), 2),
        );
        app.contact_aliases.push((
            "393331112222@s.whatsapp.net".to_string(),
            "123456789012345@lid".to_string(),
        ));
        assert_eq!(
            app.resolve_call_name("393331112222@s.whatsapp.net", "+393331112222"),
            "Mario Rossi"
        );
        assert_eq!(
            app.resolve_call_name("123456789012345@lid", "+123456789012345"),
            "Mario Rossi"
        );
        drop(dir);
    }
}
