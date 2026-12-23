use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{Local, TimeZone};

/// Delivery state of a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageStatus {
    Pending,
    Sent,
    Delivered,
    Read,
    Failed,
}

impl MessageStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Sent => "sent",
            Self::Delivered => "delivered",
            Self::Read => "read",
            Self::Failed => "failed",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "pending" => Self::Pending,
            "sent" => Self::Sent,
            "delivered" => Self::Delivered,
            "read" => Self::Read,
            "failed" => Self::Failed,
            _ => Self::Sent,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Chat {
    pub id: String,
    pub name: String,
    pub phone: String,
    pub is_group: bool,
    pub color: u8,
    pub unread: u32,
    pub pinned: bool,
    pub archived: bool,
    pub muted: bool,
    /// Hidden from the chat list and protected by the app password.
    pub locked: bool,
    pub last_preview: String,
    pub last_time: i64,
}

impl Chat {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        phone: impl Into<String>,
        is_group: bool,
    ) -> Self {
        let id = id.into();
        let color = color_for_id(&id);
        Self {
            id,
            name: name.into(),
            phone: phone.into(),
            is_group,
            color,
            unread: 0,
            pinned: false,
            archived: false,
            muted: false,
            locked: false,
            last_preview: String::new(),
            last_time: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MediaKind {
    #[default]
    Text,
    Image,
    Sticker,
    Voice,
    Video,
    VideoNote,
    Document,
    GroupInvite,
}

impl MediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Image => "image",
            Self::Sticker => "sticker",
            Self::Voice => "voice",
            Self::Video => "video",
            Self::VideoNote => "video_note",
            Self::Document => "document",
            Self::GroupInvite => "group_invite",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "image" => Self::Image,
            "sticker" => Self::Sticker,
            "voice" => Self::Voice,
            "video" => Self::Video,
            "video_note" => Self::VideoNote,
            "document" => Self::Document,
            "group_invite" => Self::GroupInvite,
            _ => Self::Text,
        }
    }

    pub fn is_downloadable(self) -> bool {
        matches!(
            self,
            Self::Image
                | Self::Sticker
                | Self::Voice
                | Self::Video
                | Self::VideoNote
                | Self::Document
        )
    }
}

/// Everything needed to download and decrypt a media message later.
#[derive(Clone, Debug, Default)]
pub struct MediaPayload {
    pub direct_path: String,
    pub media_key: Vec<u8>,
    pub file_sha256: Vec<u8>,
    pub file_enc_sha256: Vec<u8>,
    pub file_length: u64,
    pub mime: String,
    pub duration: u32,
    pub width: u32,
    pub height: u32,
    /// Optional audio part attached to a sticker.
    pub audio: Option<Box<MediaPayload>>,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub id: String,
    pub chat_id: String,
    pub wa_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub text: String,
    pub timestamp: i64,
    pub from_me: bool,
    pub status: MessageStatus,
    pub kind: MediaKind,
    pub media: Option<MediaPayload>,
    pub media_path: String,
    /// WhatsApp id of the message this one replies to, if any.
    pub reply_to_id: String,
    /// JID of the author of the quoted message.
    pub reply_to_sender: String,
    /// Short preview of the quoted message.
    pub reply_to_text: String,
    /// True when this message mentions the linked account.
    pub mentioned: bool,
    /// Reactions as (sender id, emoji).
    pub reactions: Vec<(String, String)>,
    /// True when the message was deleted for everyone.
    pub deleted: bool,
    /// Local file name of the audio part of a sticker, if downloaded.
    pub audio_path: String,
}

/// One message in the form the backend sends it to the UI.
#[derive(Clone, Debug)]
pub struct IncomingRecord {
    pub chat_id: String,
    pub chat_name: Option<String>,
    pub is_group: bool,
    pub wa_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub text: String,
    pub timestamp: i64,
    pub from_me: bool,
    pub kind: MediaKind,
    pub media: Option<MediaPayload>,
    pub reply_to_id: String,
    pub reply_to_sender: String,
    pub reply_to_text: String,
    pub mentioned: bool,
}

/// A favorite sticker synced from the phone.
#[derive(Clone, Debug)]
pub struct FavoriteSticker {
    pub filehash: String,
    pub payload: MediaPayload,
    pub file_name: String,
}

/// A contact name learned from history sync, app-state sync or live traffic.
/// Priority 2 is an address-book name, priority 1 is a push name.
#[derive(Clone, Debug)]
pub struct ContactNameRecord {
    pub jids: Vec<String>,
    pub name: String,
    pub priority: u8,
}

/// One chat the backend should enrich with contact info and an avatar.
#[derive(Clone, Debug)]
pub struct RefreshChat {
    pub chat_id: String,
    pub is_group: bool,
    pub needs_avatar: bool,
}

#[derive(Clone, Debug)]
pub enum BackendEvent {
    QrCode {
        code: String,
        expires_in: u64,
    },
    Connected {
        self_jid: Option<String>,
    },
    Disconnected {
        reason: String,
    },
    LoggedOut {
        reason: String,
    },
    Error {
        message: String,
    },
    Incoming(IncomingRecord),
    History(Vec<IncomingRecord>),
    HistoryProgress {
        progress: Option<u8>,
    },
    ContactNames(Vec<ContactNameRecord>),
    ContactAbout {
        chat_id: String,
        about: String,
    },
    ContactAliases(Vec<(String, String)>),
    Avatar {
        chat_id: String,
        bytes: Vec<u8>,
    },
    AvatarRemoved {
        chat_id: String,
    },
    ContactsDone,
    SendResult {
        local_id: String,
        wa_id: Option<String>,
        error: Option<String>,
    },
    MediaReady {
        chat_id: String,
        wa_id: String,
        file_name: String,
        audio_file: Option<String>,
    },
    MediaFailed {
        chat_id: String,
        wa_id: String,
        error: String,
    },
    Receipt {
        chat_id: String,
        wa_ids: Vec<String>,
        status: MessageStatus,
    },
    FavoriteSticker {
        filehash: String,
        payload: MediaPayload,
    },
    FavoriteStickerRemoved {
        filehash: String,
    },
    StickerReady {
        filehash: String,
        file_name: String,
    },
    StickerFailed {
        filehash: String,
        error: String,
    },
    StickerAudioReady {
        wa_id: String,
        file_name: String,
    },
    Reaction {
        chat_id: String,
        target_wa_id: String,
        sender_id: String,
        emoji: String,
    },
    Revoked {
        chat_id: String,
        target_wa_id: String,
    },
    Typing {
        chat_id: String,
        sender_id: String,
        typing: bool,
    },
    Presence {
        jid: String,
        online: bool,
    },
    Status(IncomingRecord),
    GroupCreated {
        chat_id: String,
        subject: String,
    },
    GroupFailed {
        error: String,
    },
    GroupJoined {
        chat_id: String,
        pending: bool,
    },
    GroupJoinFailed {
        error: String,
    },
    Blocklist {
        jids: Vec<String>,
    },
    BlockChanged {
        chat_id: String,
        blocked: bool,
    },
    BlockFailed {
        chat_id: String,
        error: String,
    },
    IncomingCall {
        call_id: String,
        from: String,
        from_name: String,
        is_video: bool,
    },
    CallConnected {
        call_id: String,
    },
    CallEnded {
        call_id: String,
        reason: String,
    },
    CallFailed {
        call_id: String,
        error: String,
    },
    VideoReady {
        call_id: String,
        handle: std::sync::Arc<std::sync::Mutex<Option<(usize, usize, Vec<u8>)>>>,
    },
    /// A message was pinned or unpinned in a chat.
    Pinned {
        chat_id: String,
        target_wa_id: String,
        pinned: bool,
    },
    PinFailed {
        chat_id: String,
        error: String,
    },
}

#[derive(Clone, Debug)]
pub enum BackendCommand {
    SendText {
        chat_jid: String,
        text: String,
        local_id: String,
        reply_to_id: String,
        reply_to_sender: String,
        reply_to_text: String,
    },
    EditText {
        chat_jid: String,
        original_id: String,
        text: String,
    },
    SendMedia {
        chat_jid: String,
        local_id: String,
        kind: MediaKind,
        path: String,
        mime: String,
        caption: String,
    },
    SendDocument {
        chat_jid: String,
        local_id: String,
        path: String,
        mime: String,
        file_name: String,
        caption: String,
    },
    SendSticker {
        chat_jid: String,
        local_id: String,
        path: String,
        mime: String,
    },
    DownloadSticker {
        filehash: String,
        payload: MediaPayload,
    },
    DownloadStickerAudio {
        chat_id: String,
        wa_id: String,
        payload: MediaPayload,
    },
    SendReaction {
        chat_jid: String,
        target_wa_id: String,
        target_sender: String,
        from_me: bool,
        is_group: bool,
        emoji: String,
    },
    Revoke {
        chat_jid: String,
        target_wa_id: String,
        target_sender: String,
        from_me: bool,
        is_group: bool,
    },
    SendTyping {
        chat_jid: String,
        typing: bool,
    },
    CreateGroup {
        subject: String,
        participants: Vec<String>,
    },
    JoinGroupInvite {
        group_jid: String,
        code: String,
        expiration: i64,
        admin_jid: String,
    },
    BlockContact {
        chat_jid: String,
        block: bool,
    },
    RefreshContacts {
        chats: Vec<RefreshChat>,
    },
    DownloadMedia {
        chat_id: String,
        wa_id: String,
        kind: MediaKind,
        payload: MediaPayload,
        sender_id: String,
        from_me: bool,
    },
    ResyncStickers,
    MarkRead {
        chat_jid: String,
        is_group: bool,
        items: Vec<(String, String)>,
    },
    Logout,
    Shutdown,
    StartCall {
        chat_jid: String,
        video: bool,
    },
    AcceptCall {
        call_id: String,
    },
    RejectCall {
        call_id: String,
    },
    HangupCall {
        call_id: String,
    },
    PinMessage {
        chat_jid: String,
        target_wa_id: String,
        target_sender: String,
        from_me: bool,
        is_group: bool,
        pin: bool,
    },
}

/// Stable file name for a downloaded media message.
pub fn media_file_name(wa_id: &str, mime: &str, kind: MediaKind) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in wa_id.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    let ext = if mime.contains("webp") {
        "webp"
    } else if mime.contains("png") {
        "png"
    } else if mime.contains("jpeg") || mime.contains("jpg") {
        "jpg"
    } else if mime.contains("ogg") || mime.contains("opus") {
        "ogg"
    } else if mime.contains("mp4") {
        "mp4"
    } else if mime.contains("pdf") {
        "pdf"
    } else {
        match kind {
            MediaKind::Image => "jpg",
            MediaKind::Sticker => "webp",
            MediaKind::Voice => "ogg",
            MediaKind::Video | MediaKind::VideoNote => "mp4",
            _ => "bin",
        }
    };
    format!("{hash:016x}.{ext}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Idle,
    Starting,
    WaitingForQr,
    Connecting,
    Connected,
    Disconnected,
    Failed,
}

impl ConnectionState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Not linked",
            Self::Starting => "Starting client",
            Self::WaitingForQr => "Waiting for scan",
            Self::Connecting => "Connecting",
            Self::Connected => "Connected",
            Self::Disconnected => "Disconnected",
            Self::Failed => "Connection error",
        }
    }
}

pub fn color_for_id(id: &str) -> u8 {
    let sum: u32 = id.bytes().fold(0u32, |acc, b| acc.wrapping_add(b as u32));
    (sum % 8) as u8
}

pub fn next_local_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    format!("local-{now}-{n}")
}

pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Turn a WhatsApp JID into a readable name.
pub fn name_from_jid(jid: &str) -> String {
    if let Some(user) = jid.strip_suffix("@g.us") {
        return format!("Group {}", short_id(user));
    }
    if jid.ends_with("@lid") {
        // LID numbers are internal identifiers, not phone numbers.
        return "Contact".to_string();
    }
    let user = jid.split('@').next().unwrap_or(jid);
    let user = user.split(':').next().unwrap_or(user);
    let digits: String = user.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 7 && digits.len() == user.len() {
        format!("+{}", digits)
    } else if user.is_empty() {
        "Unknown chat".to_string()
    } else {
        let mut chars = user.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => "Unknown chat".to_string(),
        }
    }
}

pub fn phone_from_jid(jid: &str) -> String {
    if jid.ends_with("@lid") || jid.ends_with("@g.us") || jid.ends_with("@broadcast") {
        return String::new();
    }
    let user = jid.split('@').next().unwrap_or(jid);
    let digits: String = user.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        String::new()
    } else {
        format!("+{digits}")
    }
}

pub fn short_id(value: &str) -> String {
    if value.len() <= 10 {
        value.to_string()
    } else {
        format!("{}…", &value[..value.len().min(8)])
    }
}

/// Normalize a user-entered phone number to a WhatsApp JID.
pub fn phone_to_jid(input: &str) -> Option<String> {
    let digits: String = input.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 7 || digits.len() > 15 {
        return None;
    }
    Some(format!("{digits}@s.whatsapp.net"))
}

pub fn initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().filter(|w| !w.is_empty()) {
        if let Some(ch) = word.chars().next() {
            if ch.is_alphanumeric() {
                out.extend(ch.to_uppercase());
            }
        }
        if out.chars().count() == 2 {
            break;
        }
    }
    if out.is_empty() {
        let fallback: String = name
            .chars()
            .filter(|c| c.is_alphanumeric())
            .take(1)
            .collect();
        out = fallback.to_uppercase();
    }
    if out.is_empty() {
        out.push('?');
    }
    out
}

pub fn format_clock(ts: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_default()
}

pub fn format_list_time(ts: i64, now: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    let Some(dt) = Local.timestamp_opt(ts, 0).single() else {
        return String::new();
    };
    let Some(now_dt) = Local.timestamp_opt(now, 0).single() else {
        return dt.format("%H:%M").to_string();
    };
    let days = now_dt
        .date_naive()
        .signed_duration_since(dt.date_naive())
        .num_days();
    if days == 0 {
        dt.format("%H:%M").to_string()
    } else if days == 1 {
        "Yesterday".to_string()
    } else if days < 7 {
        dt.format("%a").to_string()
    } else if dt.format("%Y").to_string() == now_dt.format("%Y").to_string() {
        dt.format("%d/%m/%Y").to_string()
    } else {
        dt.format("%d/%m/%y").to_string()
    }
}

pub fn format_day_separator(ts: i64, now: i64) -> String {
    let Some(dt) = Local.timestamp_opt(ts, 0).single() else {
        return String::new();
    };
    let Some(now_dt) = Local.timestamp_opt(now, 0).single() else {
        return dt.format("%d %B %Y").to_string();
    };
    let days = now_dt
        .date_naive()
        .signed_duration_since(dt.date_naive())
        .num_days();
    if days == 0 {
        "Today".to_string()
    } else if days == 1 {
        "Yesterday".to_string()
    } else if dt.format("%Y").to_string() == now_dt.format("%Y").to_string() {
        dt.format("%-d %B").to_string()
    } else {
        dt.format("%-d %B %Y").to_string()
    }
}
