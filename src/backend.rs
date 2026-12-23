use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use anyhow::{Result, anyhow};
use base64::Engine as _;
use whatsapp_rust::download::{DownloadLimits, DownloadParams, MediaType};
use whatsapp_rust::media::{self, ImageOptions};
use whatsapp_rust::prelude::*;
use whatsapp_rust::upload::UploadOptions;
use whatsapp_rust::voip::CallHandle;
use whatsapp_rust::wacore::proto_helpers::{MessageBuilderExt, MessageExt};
use whatsapp_rust::wacore::types::call::IncomingCall;
use whatsapp_rust::wacore::types::events::LazyHistorySync;
use whatsapp_rust::wacore::types::presence::{ChatActivity, PresenceStatus, ReceiptType};
use whatsapp_rust::waproto::whatsapp as wa;
use whatsapp_rust::{
    AppStateResyncMode, GroupCreateOptions, GroupParticipantOptions, MediaReuploadRequest,
    ProfilePictureLookup, ProfilePictureRequest, ProfilePictureTarget, ProfilePictureType,
    RevokeType, WAPatchName,
};

use crate::model::{
    BackendCommand, BackendEvent, ContactNameRecord, IncomingRecord, MediaKind, MediaPayload,
    MessageStatus, RefreshChat, media_file_name, name_from_jid,
};

/// Handle to the background WhatsApp runtime.
/// Network work and SQLite session storage run outside the UI thread.
pub struct Backend {
    cmd_tx: tokio::sync::mpsc::UnboundedSender<BackendCommand>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Backend {
    pub fn start(
        ui_tx: Sender<BackendEvent>,
        egui_ctx: egui::Context,
        session_path: PathBuf,
        media_dir: PathBuf,
    ) -> Self {
        let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
        let thread = thread::Builder::new()
            .name("rustwa-whatsapp".to_string())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(err) => {
                        emit(
                            &ui_tx,
                            &egui_ctx,
                            BackendEvent::Error {
                                message: format!("Could not start the network runtime: {err}"),
                            },
                        );
                        return;
                    }
                };
                runtime.block_on(async move {
                    if let Err(err) = run_backend(
                        session_path,
                        media_dir,
                        ui_tx.clone(),
                        egui_ctx.clone(),
                        cmd_rx,
                    )
                    .await
                    {
                        emit(
                            &ui_tx,
                            &egui_ctx,
                            BackendEvent::Error {
                                message: format!("{err:#}"),
                            },
                        );
                    }
                });
            })
            .ok();
        Self { cmd_tx, thread }
    }

    pub fn send(&self, command: BackendCommand) -> bool {
        self.cmd_tx.send(command).is_ok()
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(BackendCommand::Shutdown);
        // The thread is detached on purpose: closing the app must not wait on the network.
        let _ = self.thread.take();
    }
}

fn emit(tx: &Sender<BackendEvent>, ctx: &egui::Context, event: BackendEvent) {
    let _ = tx.send(event);
    ctx.request_repaint();
}

fn normalize_jid(raw: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return String::new();
    }
    if let Some((user, server)) = raw.split_once('@') {
        let user = user.split(':').next().unwrap_or(user);
        if user.is_empty() || server.is_empty() {
            return String::new();
        }
        format!("{user}@{server}")
    } else {
        raw.to_string()
    }
}

fn is_phone_name(name: &str) -> bool {
    let trimmed = name.trim();
    trimmed.starts_with('+')
        && trimmed
            .chars()
            .skip(1)
            .all(|c| c.is_ascii_digit() || c == ' ')
}

async fn run_backend(
    session_path: PathBuf,
    media_dir: PathBuf,
    tx: Sender<BackendEvent>,
    egui_ctx: egui::Context,
    mut cmd_rx: tokio::sync::mpsc::UnboundedReceiver<BackendCommand>,
) -> Result<()> {
    let _ = std::fs::create_dir_all(&media_dir);
    let media_sem = Arc::new(tokio::sync::Semaphore::new(3));
    let incoming_calls: Arc<std::sync::Mutex<std::collections::HashMap<String, IncomingCall>>> =
        Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
    let active_call: Arc<
        std::sync::Mutex<Option<(String, CallHandle, Arc<crate::audio_call::CallAudio>)>>,
    > = Arc::new(std::sync::Mutex::new(None));
    let session_str = session_path
        .to_str()
        .ok_or_else(|| anyhow!("The session path is not valid UTF-8"))?;
    let store = SqliteStore::open(session_str)
        .await
        .map_err(|e| anyhow!("Could not open the WhatsApp session store: {e}"))?;

    let tx_qr = tx.clone();
    let ctx_qr = egui_ctx.clone();
    let tx_connected = tx.clone();
    let ctx_connected = egui_ctx.clone();
    let tx_logout = tx.clone();
    let ctx_logout = egui_ctx.clone();
    let tx_msg = tx.clone();
    let ctx_msg = egui_ctx.clone();
    let tx_hist = tx.clone();
    let ctx_hist = egui_ctx.clone();

    let os_name = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    let incoming_calls_event = incoming_calls.clone();
    let builder = Bot::builder()
        .with_backend(store)
        .with_push_name("RustWA")
        .with_device_props(
            whatsapp_rust::wacore::store::DevicePropsOverride::new()
                .with_os(os_name)
                .with_platform_type(wa::device_props::PlatformType::CHROME),
        )
        .on_qr_code(move |code, timeout| {
            let tx = tx_qr.clone();
            let ctx = ctx_qr.clone();
            async move {
                emit(
                    &tx,
                    &ctx,
                    BackendEvent::QrCode {
                        code,
                        expires_in: timeout.as_secs().max(1),
                    },
                );
            }
        })
        .on_connected(move |client| {
            let tx = tx_connected.clone();
            let ctx = ctx_connected.clone();
            async move {
                let self_jid = client.pn().map(|jid| jid.to_string());
                emit(&tx, &ctx, BackendEvent::Connected { self_jid });
                let _ = client.presence().set_available().await;
                let block_client = client.clone();
                let block_tx = tx.clone();
                let block_ctx = ctx.clone();
                tokio::spawn(async move {
                    match block_client.blocking().get_blocklist().await {
                        Ok(entries) => {
                            let jids = entries
                                .into_iter()
                                .map(|entry| normalize_jid(&entry.jid.to_string()))
                                .filter(|jid| !jid.is_empty())
                                .collect();
                            emit(&block_tx, &block_ctx, BackendEvent::Blocklist { jids });
                        }
                        Err(err) => eprintln!("RustWA: blocklist fetch failed: {err}"),
                    }
                });
            }
        })
        .on_logged_out(move |info| {
            let tx = tx_logout.clone();
            let ctx = ctx_logout.clone();
            async move {
                emit(
                    &tx,
                    &ctx,
                    BackendEvent::LoggedOut {
                        reason: format!("{:?}", info.reason),
                    },
                );
            }
        })
        .on_message({
            let media_dir = media_dir.clone();
            let media_sem = media_sem.clone();
            move |mctx| {
                let tx = tx_msg.clone();
                let ctx = ctx_msg.clone();
                let media_dir = media_dir.clone();
                let media_sem = media_sem.clone();
                async move {
                    let info = &mctx.info;
                    let self_ids = self_identities(&mctx.client);
                    let base = mctx.message.get_base_message();
                    if let Some(reaction) = base.reaction_message.as_option() {
                        let target_wa_id = reaction
                            .key
                            .as_option()
                            .and_then(|key| key.id.clone())
                            .unwrap_or_default();
                        if !target_wa_id.is_empty() {
                            let chat_id = normalize_jid(&info.source.chat.to_string());
                            let sender_id = normalize_jid(&info.source.sender.to_string());
                            emit(
                                &tx,
                                &ctx,
                                BackendEvent::Reaction {
                                    chat_id,
                                    target_wa_id,
                                    sender_id,
                                    emoji: reaction.text.clone().unwrap_or_default(),
                                },
                            );
                        }
                        return;
                    }
                    if let Some(pin) = base.pin_in_chat_message.as_option() {
                        let target_wa_id = pin
                            .key
                            .as_option()
                            .and_then(|key| key.id.clone())
                            .unwrap_or_default();
                        let pinned = !matches!(
                            pin.r#type,
                            Some(wa::message::pin_in_chat_message::Type::UnpinForAll)
                        );
                        if !target_wa_id.is_empty() {
                            let chat_id = normalize_jid(&info.source.chat.to_string());
                            emit(
                                &tx,
                                &ctx,
                                BackendEvent::Pinned {
                                    chat_id,
                                    target_wa_id,
                                    pinned,
                                },
                            );
                        }
                        return;
                    }
                    if let Some(protocol) = base.protocol_message.as_option() {
                        if matches!(
                            protocol.r#type,
                            Some(wa::message::protocol_message::Type::REVOKE)
                        ) {
                            let target_wa_id = protocol
                                .key
                                .as_option()
                                .and_then(|key| key.id.clone())
                                .unwrap_or_default();
                            if !target_wa_id.is_empty() {
                                let chat_id = normalize_jid(&info.source.chat.to_string());
                                emit(
                                    &tx,
                                    &ctx,
                                    BackendEvent::Revoked {
                                        chat_id,
                                        target_wa_id,
                                    },
                                );
                            }
                        }
                        return;
                    }
                    let Some(extracted) = extract_content(&mctx.message, &self_ids) else {
                        return;
                    };
                    let Extracted {
                        kind,
                        mut media,
                        text,
                        reply_to_id,
                        reply_to_sender,
                        reply_to_text,
                        mentioned,
                    } = extracted;
                    let from_me = info.source.is_from_me;
                    let chat_id = normalize_jid(&info.source.chat.to_string());
                    let is_group = info.source.is_group || chat_id.ends_with("@g.us");
                    let sender_id = normalize_jid(&info.source.sender.to_string());
                    if kind == MediaKind::GroupInvite {
                        if let Some(payload) = media.as_mut() {
                            payload.file_sha256 = sender_id.as_bytes().to_vec();
                        }
                    }
                    let push_name = info.push_name.trim().to_string();
                    let sender_name = if from_me {
                        "You".to_string()
                    } else if !push_name.is_empty() {
                        push_name.clone()
                    } else {
                        name_from_jid(&sender_id)
                    };
                    if !from_me && !push_name.is_empty() {
                        let mut jids = vec![sender_id.clone()];
                        if !is_group && chat_id != sender_id {
                            jids.push(chat_id.clone());
                        }
                        emit(
                            &tx,
                            &ctx,
                            BackendEvent::ContactNames(vec![ContactNameRecord {
                                jids,
                                name: push_name.clone(),
                                priority: 1,
                            }]),
                        );
                    }
                    // LID senders have no phone number; ask WhatsApp who they are so
                    // names and aliases replace the internal LID identifier.
                    if !from_me {
                        let mut lids: Vec<String> = Vec::new();
                        if sender_id.ends_with("@lid") {
                            lids.push(sender_id.clone());
                        }
                        if chat_id.ends_with("@lid") && chat_id != sender_id {
                            lids.push(chat_id.clone());
                        }
                        if !lids.is_empty() {
                            let client = mctx.client.clone();
                            let tx_lid = tx.clone();
                            let ctx_lid = ctx.clone();
                            let hint = if push_name.is_empty() {
                                None
                            } else {
                                Some(push_name.clone())
                            };
                            tokio::spawn(async move {
                                resolve_lid_contacts(client, tx_lid, ctx_lid, lids, hint).await;
                            });
                        }
                    }
                    let chat_name = if !is_group && !from_me {
                        Some(sender_name.clone())
                    } else {
                        None
                    };
                    let wa_id = info.id.to_string();
                    let record = IncomingRecord {
                        chat_id: chat_id.clone(),
                        chat_name,
                        is_group,
                        wa_id: wa_id.clone(),
                        sender_id: sender_id.clone(),
                        sender_name,
                        text,
                        timestamp: info.timestamp.as_secs() as i64,
                        from_me,
                        kind,
                        media: media.clone(),
                        reply_to_id,
                        reply_to_sender,
                        reply_to_text,
                        mentioned,
                    };
                    if chat_id == "status@broadcast" {
                        emit(&tx, &ctx, BackendEvent::Status(record));
                        return;
                    }
                    emit(&tx, &ctx, BackendEvent::Incoming(record));
                    if kind.is_downloadable() {
                        if let Some(payload) = media {
                            if !payload.direct_path.is_empty() && !wa_id.is_empty() {
                                let client = mctx.client.clone();
                                tokio::spawn(download_media(
                                    client, tx, ctx, media_dir, media_sem, chat_id, wa_id, kind,
                                    payload, sender_id, from_me,
                                ));
                            }
                        }
                    }
                }
            }
        })
        .on_event(move |event, client| {
            let tx = tx_hist.clone();
            let ctx = ctx_hist.clone();
            let incoming_calls = incoming_calls_event.clone();
            async move {
                match event.as_ref() {
                    Event::HistorySync(lazy) => {
                        let self_ids = self_identities(&client);
                        let bundle = history_bundle(lazy, &self_ids);
                        if !bundle.aliases.is_empty() {
                            emit(&tx, &ctx, BackendEvent::ContactAliases(bundle.aliases));
                        }
                        if !bundle.contacts.is_empty() {
                            emit(&tx, &ctx, BackendEvent::ContactNames(bundle.contacts));
                        }
                        if !bundle.records.is_empty() {
                            emit(&tx, &ctx, BackendEvent::History(bundle.records));
                        }
                        emit(
                            &tx,
                            &ctx,
                            BackendEvent::HistoryProgress {
                                progress: bundle.progress,
                            },
                        );
                    }
                    Event::ContactUpdate(update) => {
                        let action = &update.action;
                        let name = action
                            .full_name
                            .clone()
                            .or_else(|| action.first_name.clone())
                            .unwrap_or_default();
                        let name = name.trim().to_string();
                        if !name.is_empty() {
                            let mut jids = Vec::new();
                            push_jid(&mut jids, &update.jid.to_string());
                            if let Some(pn) = action.pn_jid.as_deref() {
                                push_jid(&mut jids, pn);
                            }
                            if let Some(lid) = action.lid_jid.as_deref() {
                                push_jid(&mut jids, lid);
                            }
                            if !jids.is_empty() {
                                emit(
                                    &tx,
                                    &ctx,
                                    BackendEvent::ContactNames(vec![ContactNameRecord {
                                        jids,
                                        name,
                                        priority: 2,
                                    }]),
                                );
                            }
                        }
                    }
                    Event::PictureUpdate(update) => {
                        let chat_id = normalize_jid(&update.jid.to_string());
                        if chat_id.is_empty() {
                            return;
                        }
                        if update.removed {
                            emit(&tx, &ctx, BackendEvent::AvatarRemoved { chat_id });
                        } else {
                            let tx = tx.clone();
                            let ctx = ctx.clone();
                            let client = client.clone();
                            tokio::spawn(async move {
                                refresh_single_avatar(client, tx, ctx, chat_id).await;
                            });
                        }
                    }
                    Event::FavoriteStickerUpdate(update) => {
                        let filehash = update.filehash.clone();
                        if update.action.is_favorite == Some(false) {
                            emit(&tx, &ctx, BackendEvent::FavoriteStickerRemoved { filehash });
                        } else {
                            let action = &update.action;
                            let file_sha256 = base64::engine::general_purpose::STANDARD
                                .decode(&filehash)
                                .unwrap_or_default();
                            let payload = MediaPayload {
                                direct_path: action.direct_path.clone().unwrap_or_default(),
                                media_key: action.media_key.clone().unwrap_or_default(),
                                file_sha256,
                                file_enc_sha256: action.file_enc_sha256.clone().unwrap_or_default(),
                                file_length: action.file_length.unwrap_or(0),
                                mime: action
                                    .mimetype
                                    .clone()
                                    .unwrap_or_else(|| "image/webp".to_string()),
                                duration: 0,
                                width: action.width.unwrap_or(0),
                                height: action.height.unwrap_or(0),
                                audio: None,
                            };
                            emit(
                                &tx,
                                &ctx,
                                BackendEvent::FavoriteSticker { filehash, payload },
                            );
                        }
                    }
                    Event::Presence(update) => {
                        let jid = normalize_jid(&update.from.to_string());
                        let online = matches!(update.status, PresenceStatus::Available);
                        if !jid.is_empty() {
                            emit(&tx, &ctx, BackendEvent::Presence { jid, online });
                        }
                    }
                    Event::ChatPresence(update) => {
                        let chat_id = normalize_jid(&update.source.chat.to_string());
                        let sender_id = normalize_jid(&update.source.sender.to_string());
                        let typing = !matches!(update.state, ChatActivity::Idle);
                        if !chat_id.is_empty() {
                            emit(
                                &tx,
                                &ctx,
                                BackendEvent::Typing {
                                    chat_id,
                                    sender_id,
                                    typing,
                                },
                            );
                        }
                    }
                    Event::Receipt(receipt) => {
                        if receipt.source.is_from_me {
                            return;
                        }
                        let status = match receipt.r#type {
                            ReceiptType::Delivered => MessageStatus::Delivered,
                            ReceiptType::Read | ReceiptType::Played => MessageStatus::Read,
                            _ => return,
                        };
                        let chat_id = normalize_jid(&receipt.source.chat.to_string());
                        let wa_ids: Vec<String> = receipt
                            .message_ids
                            .iter()
                            .map(|id| id.to_string())
                            .filter(|id| !id.is_empty())
                            .collect();
                        if !wa_ids.is_empty() {
                            emit(
                                &tx,
                                &ctx,
                                BackendEvent::Receipt {
                                    chat_id,
                                    wa_ids,
                                    status,
                                },
                            );
                        }
                    }
                    Event::IncomingCall(inc) => {
                        let inc = inc.as_ref().clone();
                        let call_id = inc.action.call_id().to_string();
                        let is_video = match &inc.action {
                            whatsapp_rust::wacore::types::call::CallAction::Offer {
                                is_video,
                                ..
                            } => *is_video,
                            whatsapp_rust::wacore::types::call::CallAction::OfferNotice {
                                is_video,
                                ..
                            } => *is_video,
                            _ => false,
                        };
                        let from = normalize_jid(&inc.from.to_string());
                        let from_name = inc.notify.clone().unwrap_or_default();
                        incoming_calls.lock().unwrap().insert(call_id.clone(), inc);
                        emit(
                            &tx,
                            &ctx,
                            BackendEvent::IncomingCall {
                                call_id,
                                from,
                                from_name,
                                is_video,
                            },
                        );
                    }
                    Event::MissedCall(mc) => {
                        let from = normalize_jid(&mc.from.to_string());
                        emit(
                            &tx,
                            &ctx,
                            BackendEvent::CallEnded {
                                call_id: mc.call_id.clone(),
                                reason: "missed".to_string(),
                            },
                        );
                        let _ = from;
                    }
                    _ => {}
                }
            }
        });

    if !cmd_rx.is_closed() {
        emit(
            &tx,
            &egui_ctx,
            BackendEvent::Disconnected {
                reason: "Starting".to_string(),
            },
        );
    }

    let bot = match builder.build().await {
        Ok(bot) => bot,
        Err(err) => {
            emit(
                &tx,
                &egui_ctx,
                BackendEvent::Error {
                    message: format!("Could not start WhatsApp: {err}"),
                },
            );
            return Ok(());
        }
    };

    let client = bot.client();
    let mut handle = bot.spawn();
    let resync_done = Arc::new(AtomicBool::new(false));

    loop {
        tokio::select! {
            _ = &mut handle => {
                emit(&tx, &egui_ctx, BackendEvent::Disconnected { reason: "The WhatsApp session closed.".to_string() });
                break;
            }
            command = cmd_rx.recv() => {
                match command {
                    Some(BackendCommand::SendText { chat_jid, text, local_id, reply_to_id, reply_to_sender, reply_to_text }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        tokio::spawn(async move {
                            let result: Result<String, String> = match chat_jid.parse::<Jid>() {
                                Ok(jid) => {
                                    let message = if reply_to_id.is_empty() {
                                        wa::Message::text(text)
                                    } else {
                                        let mut context = wa::ContextInfo::default();
                                        context.stanza_id = Some(reply_to_id);
                                        if !reply_to_sender.is_empty() && reply_to_sender != "me" {
                                            context.participant = Some(reply_to_sender);
                                        }
                                        let quoted = if reply_to_text.is_empty() {
                                            wa::Message::default()
                                        } else {
                                            wa::Message::text(reply_to_text)
                                        };
                                        context.quoted_message =
                                            whatsapp_rust::waproto::protobuf::MessageField::some(quoted);
                                        wa::Message::text_with_context(text, context)
                                    };
                                    match client.send_message(jid, message).await {
                                        Ok(sent) => Ok(sent.message_id.to_string()),
                                        Err(err) => Err(err.to_string()),
                                    }
                                }
                                Err(err) => Err(format!("Invalid chat address: {err}")),
                            };
                            match result {
                                Ok(wa_id) => emit(&tx, &ctx, BackendEvent::SendResult { local_id, wa_id: Some(wa_id), error: None }),
                                Err(error) => emit(&tx, &ctx, BackendEvent::SendResult { local_id, wa_id: None, error: Some(error) }),
                            }
                        });
                    }
                    Some(BackendCommand::SendDocument { chat_jid, local_id, path, mime, file_name, caption }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        tokio::spawn(async move {
                            let result: Result<String, String> = async {
                                let jid = chat_jid
                                    .parse::<Jid>()
                                    .map_err(|err| format!("Invalid chat address: {err}"))?;
                                let data = std::fs::read(&path)
                                    .map_err(|err| format!("Could not read the document: {err}"))?;
                                let mime = if mime.trim().is_empty() {
                                    "application/octet-stream".to_string()
                                } else {
                                    mime
                                };
                                let upload = client
                                    .upload(data, MediaType::Document, UploadOptions::default())
                                    .await
                                    .map_err(|err| err.to_string())?;
                                let mut options = media::DocumentOptions::default();
                                options.mimetype = Some(mime);
                                options.file_name = Some(file_name);
                                if !caption.trim().is_empty() {
                                    options.caption = Some(caption);
                                }
                                if let Some(thumb) = make_jpeg_thumbnail(&path) {
                                    options.jpeg_thumbnail = Some(thumb);
                                }
                                let message = media::document_message(upload, options);
                                let sent = client
                                    .send_message(jid, message)
                                    .await
                                    .map_err(|err| err.to_string())?;
                                Ok(sent.message_id.to_string())
                            }
                            .await;
                            match result {
                                Ok(wa_id) => emit(&tx, &ctx, BackendEvent::SendResult { local_id, wa_id: Some(wa_id), error: None }),
                                Err(error) => emit(&tx, &ctx, BackendEvent::SendResult { local_id, wa_id: None, error: Some(error) }),
                            }
                        });
                    }
                    Some(BackendCommand::ResyncStickers) => {
                        let client = client.clone();
                        tokio::spawn(async move {
                            let _ = client
                                .resync_app_state([WAPatchName::RegularLow], AppStateResyncMode::Snapshot)
                                .await;
                        });
                    }
                    Some(BackendCommand::DownloadStickerAudio { chat_id: _, wa_id, payload }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        let media_dir = media_dir.clone();
                        tokio::spawn(async move {
                            let params = match DownloadParams::encrypted(
                                payload.direct_path.clone(),
                                &payload.media_key,
                                &payload.file_sha256,
                                &payload.file_enc_sha256,
                                payload.file_length,
                                MediaType::Ptt,
                            ) {
                                Ok(params) => params,
                                Err(err) => {
                                    eprintln!("RustWA: sticker audio request failed: {err}");
                                    return;
                                }
                            };
                            match client.download(&params, DownloadLimits::default()).await {
                                Ok(bytes) => {
                                    let file_name = media_file_name(&format!("{wa_id}:audio"), &payload.mime, MediaKind::Voice);
                                    let _ = std::fs::create_dir_all(&media_dir);
                                    if std::fs::write(media_dir.join(&file_name), &bytes).is_ok() {
                                        emit(&tx, &ctx, BackendEvent::StickerAudioReady { wa_id, file_name });
                                    }
                                }
                                Err(err) => eprintln!("RustWA: sticker audio download failed: {err}"),
                            }
                        });
                    }
                    Some(BackendCommand::SendReaction { chat_jid, target_wa_id, target_sender, from_me, is_group, emoji }) => {
                        let client = client.clone();
                        tokio::spawn(async move {
                            let Ok(chat) = chat_jid.parse::<Jid>() else {
                                return;
                            };
                            let mut key = wa::MessageKey::default();
                            key.remote_jid = Some(chat_jid.clone());
                            key.from_me = Some(from_me);
                            key.id = Some(target_wa_id);
                            if is_group {
                                let participant = if from_me {
                                    client.pn().map(|jid| jid.to_string()).unwrap_or_default()
                                } else {
                                    target_sender
                                };
                                if !participant.is_empty() {
                                    key.participant = Some(participant);
                                }
                            }
                            if let Err(err) = client.send_reaction_raw(chat, key, &emoji).await {
                                eprintln!("RustWA: could not send reaction: {err}");
                            }
                        });
                    }
                    Some(BackendCommand::Revoke { chat_jid, target_wa_id, target_sender, from_me, is_group }) => {
                        let client = client.clone();
                        tokio::spawn(async move {
                            let Ok(chat) = chat_jid.parse::<Jid>() else {
                                return;
                            };
                            let result = if from_me {
                                client.revoke_message_raw(chat, target_wa_id, RevokeType::Sender).await
                            } else if is_group {
                                match target_sender.parse::<Jid>() {
                                    Ok(sender) => {
                                        client
                                            .revoke_message_raw(chat, target_wa_id, RevokeType::Admin { original_sender: sender })
                                            .await
                                    }
                                    Err(_) => return,
                                }
                            } else {
                                return;
                            };
                            if let Err(err) = result {
                                eprintln!("RustWA: could not delete message: {err}");
                            }
                        });
                    }
                    Some(BackendCommand::SendTyping { chat_jid, typing }) => {
                        let client = client.clone();
                        tokio::spawn(async move {
                            let Ok(chat) = chat_jid.parse::<Jid>() else {
                                return;
                            };
                            let _ = if typing {
                                client.chatstate().send_composing(&chat).await
                            } else {
                                client.chatstate().send_paused(&chat).await
                            };
                        });
                    }
                    Some(BackendCommand::CreateGroup { subject, participants }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        tokio::spawn(async move {
                            let mut jids: Vec<Jid> = Vec::new();
                            for raw in participants {
                                let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
                                if digits.len() < 7 {
                                    continue;
                                }
                                if let Ok(jid) = format!("{digits}@s.whatsapp.net").parse::<Jid>() {
                                    if !jids.contains(&jid) {
                                        jids.push(jid);
                                    }
                                }
                            }
                            if jids.is_empty() {
                                emit(&tx, &ctx, BackendEvent::GroupFailed { error: "Add at least one valid phone number.".to_string() });
                                return;
                            }
                            let options = GroupCreateOptions::new(subject.clone()).with_participants(
                                jids.into_iter().map(GroupParticipantOptions::new).collect(),
                            );
                            match client.groups().create_group(options).await {
                                Ok(result) => {
                                    let chat_id = normalize_jid(&result.metadata.id.to_string());
                                    let name = result.metadata.subject.unwrap_or(subject);
                                    emit(&tx, &ctx, BackendEvent::GroupCreated { chat_id, subject: name });
                                }
                                Err(err) => {
                                    emit(&tx, &ctx, BackendEvent::GroupFailed { error: err.to_string() });
                                }
                            }
                        });
                    }
                    Some(BackendCommand::JoinGroupInvite { group_jid, code, expiration, admin_jid }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        tokio::spawn(async move {
                            let result = async {
                                if code.trim().is_empty() {
                                    return Err("Missing invite code".to_string());
                                }
                                if !group_jid.trim().is_empty() && !admin_jid.trim().is_empty() {
                                    let group = group_jid
                                        .parse::<Jid>()
                                        .map_err(|e| format!("Invalid group address: {e}"))?;
                                    let admin = admin_jid
                                        .parse::<Jid>()
                                        .map_err(|e| format!("Invalid admin address: {e}"))?;
                                    client
                                        .groups()
                                        .join_with_invite_v4(group, &code, expiration, admin)
                                        .await
                                        .map_err(|e| e.to_string())
                                } else {
                                    client
                                        .groups()
                                        .join_with_invite_code(&code)
                                        .await
                                        .map_err(|e| e.to_string())
                                }
                            }
                            .await;
                            match result {
                                Ok(res) => {
                                    let chat_id = normalize_jid(&res.group_jid().to_string());
                                    let pending = matches!(res, whatsapp_rust::JoinGroupResult::PendingApproval(_));
                                    emit(&tx, &ctx, BackendEvent::GroupJoined { chat_id, pending });
                                }
                                Err(error) => {
                                    emit(&tx, &ctx, BackendEvent::GroupJoinFailed { error });
                                }
                            }
                        });
                    }
                    Some(BackendCommand::BlockContact { chat_jid, block }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        tokio::spawn(async move {
                            let result: Result<(), String> = async {
                                let jid = chat_jid
                                    .parse::<Jid>()
                                    .map_err(|err| format!("Invalid chat address: {err}"))?;
                                if block {
                                    client.blocking().block(&jid).await.map_err(|err| err.to_string())
                                } else {
                                    client.blocking().unblock(&jid).await.map_err(|err| err.to_string())
                                }
                            }
                            .await;
                            match result {
                                Ok(()) => emit(
                                    &tx,
                                    &ctx,
                                    BackendEvent::BlockChanged {
                                        chat_id: normalize_jid(&chat_jid),
                                        blocked: block,
                                    },
                                ),
                                Err(error) => emit(
                                    &tx,
                                    &ctx,
                                    BackendEvent::BlockFailed {
                                        chat_id: normalize_jid(&chat_jid),
                                        error,
                                    },
                                ),
                            }
                        });
                    }
                    Some(BackendCommand::EditText { chat_jid, original_id, text }) => {
                        let client = client.clone();
                        tokio::spawn(async move {
                            let _ = async {
                                let jid = chat_jid.parse::<Jid>().map_err(|err| err.to_string())?;
                                let options = whatsapp_rust::send::EditOptions::default();
                                client
                                    .edit_message_raw(jid, original_id, wa::Message::text(text), options)
                                    .await
                                    .map_err(|err| err.to_string())?;
                                Ok::<(), String>(())
                            }
                            .await;
                        });
                    }
                    Some(BackendCommand::SendMedia { chat_jid, local_id, kind: _, path, mime, caption }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        tokio::spawn(async move {
                            let result: Result<String, String> = async {
                                let jid = chat_jid
                                    .parse::<Jid>()
                                    .map_err(|err| format!("Invalid chat address: {err}"))?;
                                let data = std::fs::read(&path)
                                    .map_err(|err| format!("Could not read the photo: {err}"))?;
                                let upload = client
                                    .upload(data, MediaType::Image, UploadOptions::default())
                                    .await
                                    .map_err(|err| err.to_string())?;
                                let mut options = ImageOptions::default().with_mimetype(mime);
                                if !caption.trim().is_empty() {
                                    options = options.with_caption(caption);
                                }
                                if let Some(thumb) = make_jpeg_thumbnail(&path) {
                                    options = options.with_jpeg_thumbnail(thumb);
                                }
                                let message = media::image_message(upload, options);
                                let sent = client
                                    .send_message(jid, message)
                                    .await
                                    .map_err(|err| err.to_string())?;
                                Ok(sent.message_id.to_string())
                            }
                            .await;
                            match result {
                                Ok(wa_id) => emit(&tx, &ctx, BackendEvent::SendResult { local_id, wa_id: Some(wa_id), error: None }),
                                Err(error) => emit(&tx, &ctx, BackendEvent::SendResult { local_id, wa_id: None, error: Some(error) }),
                            }
                        });
                    }
                    Some(BackendCommand::SendSticker { chat_jid, local_id, path, mime }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        tokio::spawn(async move {
                            let result: Result<String, String> = async {
                                let jid = chat_jid
                                    .parse::<Jid>()
                                    .map_err(|err| format!("Invalid chat address: {err}"))?;
                                let data = std::fs::read(&path)
                                    .map_err(|err| format!("Could not read the sticker: {err}"))?;
                                let upload = client
                                    .upload(data, MediaType::Sticker, UploadOptions::default())
                                    .await
                                    .map_err(|err| err.to_string())?;
                                let mut sticker = wa::message::StickerMessage::default();
                                sticker.url = Some(upload.url);
                                sticker.direct_path = Some(upload.direct_path);
                                sticker.media_key = Some(upload.media_key.to_vec());
                                sticker.file_sha256 = Some(upload.file_sha256.to_vec());
                                sticker.file_enc_sha256 = Some(upload.file_enc_sha256.to_vec());
                                sticker.file_length = Some(upload.file_length);
                                sticker.media_key_timestamp = Some(upload.media_key_timestamp);
                                sticker.mimetype = Some(if mime.is_empty() { "image/webp".to_string() } else { mime });
                                sticker.width = Some(512);
                                sticker.height = Some(512);
                                let mut message = wa::Message::default();
                                message.sticker_message =
                                    whatsapp_rust::waproto::protobuf::MessageField::some(sticker);
                                let sent = client
                                    .send_message(jid, message)
                                    .await
                                    .map_err(|err| err.to_string())?;
                                Ok(sent.message_id.to_string())
                            }
                            .await;
                            match result {
                                Ok(wa_id) => emit(&tx, &ctx, BackendEvent::SendResult { local_id, wa_id: Some(wa_id), error: None }),
                                Err(error) => emit(&tx, &ctx, BackendEvent::SendResult { local_id, wa_id: None, error: Some(error) }),
                            }
                        });
                    }
                    Some(BackendCommand::DownloadSticker { filehash, payload }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        let media_dir = media_dir.clone();
                        tokio::spawn(async move {
                            let params = match DownloadParams::encrypted(
                                payload.direct_path.clone(),
                                &payload.media_key,
                                &payload.file_sha256,
                                &payload.file_enc_sha256,
                                payload.file_length,
                                MediaType::Sticker,
                            ) {
                                Ok(params) => params,
                                Err(err) => {
                                    emit(&tx, &ctx, BackendEvent::StickerFailed { filehash, error: err.to_string() });
                                    return;
                                }
                            };
                            match client.download(&params, DownloadLimits::default()).await {
                                Ok(bytes) => {
                                    let file_name = media_file_name(&filehash, &payload.mime, MediaKind::Sticker);
                                    let _ = std::fs::create_dir_all(&media_dir);
                                    match std::fs::write(media_dir.join(&file_name), &bytes) {
                                        Ok(()) => emit(&tx, &ctx, BackendEvent::StickerReady { filehash, file_name }),
                                        Err(err) => emit(&tx, &ctx, BackendEvent::StickerFailed { filehash, error: format!("Could not save sticker: {err}") }),
                                    }
                                }
                                Err(err) => emit(&tx, &ctx, BackendEvent::StickerFailed { filehash, error: err.to_string() }),
                            }
                        });
                    }
                    Some(BackendCommand::DownloadMedia { chat_id, wa_id, kind, payload, sender_id, from_me }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        let media_dir = media_dir.clone();
                        let media_sem = media_sem.clone();
                        tokio::spawn(async move {
                            download_media(client, tx, ctx, media_dir, media_sem, chat_id, wa_id, kind, payload, sender_id, from_me).await;
                        });
                    }
                    Some(BackendCommand::MarkRead { chat_jid, is_group, items }) => {
                        let client = client.clone();
                        tokio::spawn(async move {
                            let Ok(chat) = chat_jid.parse::<Jid>() else {
                                return;
                            };
                            for (wa_id, sender_id) in items {
                                let sender = if is_group {
                                    sender_id.parse::<Jid>().ok()
                                } else {
                                    None
                                };
                                let _ = client.mark_as_read(&chat, sender.as_ref(), &[wa_id.as_str()]).await;
                            }
                        });
                    }
                    Some(BackendCommand::RefreshContacts { chats }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        let resync_done = resync_done.clone();
                        tokio::spawn(async move {
                            sync_contacts(client, tx, ctx, chats, resync_done).await;
                        });
                    }
                    Some(BackendCommand::StartCall { chat_jid, video }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        let active_call = active_call.clone();
                        tokio::spawn(async move {
                            // resolve peer jid
                            let peer_str = chat_jid.clone();
                            let peer: whatsapp_rust::wacore_binary::Jid = peer_str.parse().unwrap_or_else(|_| whatsapp_rust::wacore_binary::Jid::new(&peer_str, whatsapp_rust::wacore_binary::Server::Pn));
                            let audio = match crate::audio_call::CallAudio::new() {
                                Ok(a) => a,
                                Err(e) => { emit(&tx, &ctx, BackendEvent::CallFailed { call_id: String::new(), error: e }); return; }
                            };
                            let started = if video {
                                match crate::video_call::new_camera_source() {
                                    Ok(src) => {
                                        let sink = crate::video_call::new_remote_sink();
                                        let handle = sink.latest.clone();
                                        emit(&tx, &ctx, BackendEvent::VideoReady { call_id: String::new(), handle });
                                        client.voip().call(&peer).audio_opus(crate::audio_call::CallAudioSource(audio.clone()), crate::audio_call::CallAudioSink(audio.clone())).video(src, sink).start().await
                                    }
                                    Err(e) => { emit(&tx, &ctx, BackendEvent::CallFailed { call_id: String::new(), error: e }); return; }
                                }
                            } else {
                                client.voip().call(&peer).audio_opus(crate::audio_call::CallAudioSource(audio.clone()), crate::audio_call::CallAudioSink(audio.clone())).start().await
                            };
                            match started {
                                Ok(handle) => {
                                    let call_id = handle.call_id().to_string();
                                    // spawn event watcher
                                    let tx2 = tx.clone();
                                    let ctx2 = ctx.clone();
                                    let h2 = handle.clone();
                                    let active2 = active_call.clone();
                                    tokio::spawn(async move {
                                        let mut events = h2.take_events();
                                        if let Some(mut rx) = events {
                                            while let Ok(ev) = rx.recv().await {
                                                // CallEvent variants? Just log; ended handled below
                                                let _ = ev;
                                            }
                                        }
                                        h2.wait_ended().await;
                                        active2.lock().unwrap().take();
                                        emit(&tx2, &ctx2, BackendEvent::CallEnded { call_id: h2.call_id().to_string(), reason: "ended".to_string() });
                                    });
                                    *active_call.lock().unwrap() = Some((call_id.clone(), handle, audio));
                                    emit(&tx, &ctx, BackendEvent::CallConnected { call_id });
                                }
                                Err(e) => emit(&tx, &ctx, BackendEvent::CallFailed { call_id: String::new(), error: e.to_string() }),
                            }
                            let _ = video;
                        });
                    }
                    Some(BackendCommand::AcceptCall { call_id }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        let incoming_calls = incoming_calls.clone();
                        let active_call = active_call.clone();
                        tokio::spawn(async move {
                            let inc = incoming_calls.lock().unwrap().remove(&call_id);
                            let Some(inc) = inc else {
                                emit(&tx, &ctx, BackendEvent::CallFailed { call_id: call_id.clone(), error: "Unknown incoming call".to_string() });
                                return;
                            };
                            let is_video = match &inc.action {
                                whatsapp_rust::wacore::types::call::CallAction::Offer { is_video, .. } => *is_video,
                                whatsapp_rust::wacore::types::call::CallAction::OfferNotice { is_video, .. } => *is_video,
                                _ => false,
                            };
                            let audio = match crate::audio_call::CallAudio::new() {
                                Ok(a) => a,
                                Err(e) => { emit(&tx, &ctx, BackendEvent::CallFailed { call_id: call_id.clone(), error: e }); return; }
                            };
                            let accepted = if is_video {
                                match crate::video_call::new_camera_source() {
                                    Ok(src) => {
                                        let sink = crate::video_call::new_remote_sink();
                                        let handle = sink.latest.clone();
                                        emit(&tx, &ctx, BackendEvent::VideoReady { call_id: call_id.clone(), handle });
                                        client.voip().accept(&inc).audio_opus(crate::audio_call::CallAudioSource(audio.clone()), crate::audio_call::CallAudioSink(audio.clone())).video(src, sink).start().await
                                    }
                                    Err(e) => { emit(&tx, &ctx, BackendEvent::CallFailed { call_id: call_id.clone(), error: e }); return; }
                                }
                            } else {
                                client.voip().accept(&inc).audio_opus(crate::audio_call::CallAudioSource(audio.clone()), crate::audio_call::CallAudioSink(audio.clone())).start().await
                            };
                            match accepted {
                                Ok(handle) => {
                                    let cid = handle.call_id().to_string();
                                    let tx2 = tx.clone();
                                    let ctx2 = ctx.clone();
                                    let h2 = handle.clone();
                                    let active2 = active_call.clone();
                                    tokio::spawn(async move {
                                        let mut events = h2.take_events();
                                        if let Some(mut rx) = events {
                                            while let Ok(_ev) = rx.recv().await {}
                                        }
                                        h2.wait_ended().await;
                                        active2.lock().unwrap().take();
                                        emit(&tx2, &ctx2, BackendEvent::CallEnded { call_id: h2.call_id().to_string(), reason: "ended".to_string() });
                                    });
                                    *active_call.lock().unwrap() = Some((cid.clone(), handle, audio));
                                    emit(&tx, &ctx, BackendEvent::CallConnected { call_id: cid });
                                }
                                Err(e) => emit(&tx, &ctx, BackendEvent::CallFailed { call_id: call_id.clone(), error: e.to_string() }),
                            }
                        });
                    }
                    Some(BackendCommand::RejectCall { call_id }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        let incoming_calls = incoming_calls.clone();
                        tokio::spawn(async move {
                            let inc = incoming_calls.lock().unwrap().remove(&call_id);
                            if let Some(inc) = inc {
                                let _ = client.voip().reject_call(inc.action.call_id(), &inc.from, inc.action.call_creator()).await;
                            }
                            emit(&tx, &ctx, BackendEvent::CallEnded { call_id, reason: "rejected".to_string() });
                        });
                    }
                    Some(BackendCommand::HangupCall { call_id }) => {
                        let active_call = active_call.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        tokio::spawn(async move {
                            let handle = {
                                let mut guard = active_call.lock().unwrap();
                                if guard.as_ref().map(|(id,_,_)| id == &call_id).unwrap_or(false) {
                                    let (_, h, _) = guard.take().unwrap();
                                    Some(h)
                                } else { None }
                            };
                            if let Some(h) = handle {
                                let _ = h.terminate().await;
                            }
                            emit(&tx, &ctx, BackendEvent::CallEnded { call_id, reason: "hangup".to_string() });
                        });
                    }
                    Some(BackendCommand::PinMessage { chat_jid, target_wa_id, target_sender, from_me, is_group, pin }) => {
                        let client = client.clone();
                        let tx = tx.clone();
                        let ctx = egui_ctx.clone();
                        tokio::spawn(async move {
                            let chat_id = normalize_jid(&chat_jid);
                            let Ok(chat) = chat_jid.parse::<Jid>() else {
                                emit(&tx, &ctx, BackendEvent::PinFailed { chat_id, error: "Invalid chat address".to_string() });
                                return;
                            };
                            let mut key = wa::MessageKey::default();
                            key.remote_jid = Some(chat_jid.clone());
                            key.from_me = Some(from_me);
                            key.id = Some(target_wa_id.clone());
                            if is_group {
                                let participant = if from_me {
                                    client.pn().map(|jid| jid.to_string()).unwrap_or_default()
                                } else {
                                    target_sender
                                };
                                if !participant.is_empty() {
                                    key.participant = Some(participant);
                                }
                            }
                            let result = if pin {
                                client.pin_message_raw(chat, key, whatsapp_rust::send::PinDuration::Days7).await
                            } else {
                                client.unpin_message_raw(chat, key).await
                            };
                            match result {
                                Ok(_) => emit(&tx, &ctx, BackendEvent::Pinned { chat_id, target_wa_id, pinned: pin }),
                                Err(err) => emit(&tx, &ctx, BackendEvent::PinFailed { chat_id, error: err.to_string() }),
                            }
                        });
                    }
                    Some(BackendCommand::Logout) => {
                        let client = client.clone();
                        tokio::spawn(async move {
                            let _ = client.logout().await;
                        });
                    }
                    Some(BackendCommand::Shutdown) | None => {
                        break;
                    }
                }
            }
        }
    }
    Ok(())
}

fn push_jid(jids: &mut Vec<String>, raw: &str) {
    let jid = normalize_jid(raw);
    if !jid.is_empty() && !jids.contains(&jid) {
        jids.push(jid);
    }
}

fn remember_name(names: &mut HashMap<String, (String, u8)>, jid: &str, name: &str, priority: u8) {
    let jid = normalize_jid(jid);
    let name = name.trim();
    if jid.is_empty() || name.is_empty() || is_phone_name(name) {
        return;
    }
    match names.get(&jid) {
        Some((_, existing)) if *existing > priority => {}
        _ => {
            names.insert(jid, (name.to_string(), priority));
        }
    }
}

struct HistoryBundle {
    records: Vec<IncomingRecord>,
    contacts: Vec<ContactNameRecord>,
    aliases: Vec<(String, String)>,
    progress: Option<u8>,
}

fn history_bundle(lazy: &LazyHistorySync, self_ids: &[String]) -> HistoryBundle {
    let Some(history) = lazy.get() else {
        return HistoryBundle {
            records: Vec::new(),
            contacts: Vec::new(),
            aliases: Vec::new(),
            progress: None,
        };
    };

    let progress = history.progress.map(|value| value.min(100) as u8);
    let mut names: HashMap<String, (String, u8)> = HashMap::new();
    let mut aliases: Vec<(String, String)> = Vec::new();
    let mut aliases_seen: HashMap<String, String> = HashMap::new();
    let mut add_alias = |a: &str, b: &str| {
        let a = normalize_jid(a);
        let b = normalize_jid(b);
        if a.is_empty() || b.is_empty() || a == b {
            return;
        }
        if aliases_seen.get(&a) == Some(&b) {
            return;
        }
        aliases_seen.insert(a.clone(), b.clone());
        aliases.push((a, b));
    };

    for mapping in &history.phone_number_to_lid_mappings {
        if let (Some(pn), Some(lid)) = (mapping.pn_jid.as_deref(), mapping.lid_jid.as_deref()) {
            add_alias(pn, lid);
        }
    }
    for inline in &history.inline_contacts {
        let name = inline
            .full_name
            .as_deref()
            .or(inline.first_name.as_deref())
            .unwrap_or_default();
        let pn = inline
            .pn_jid
            .as_deref()
            .map(normalize_jid)
            .unwrap_or_default();
        let lid = inline
            .lid_jid
            .as_deref()
            .map(normalize_jid)
            .unwrap_or_default();
        if !pn.is_empty() && !lid.is_empty() {
            add_alias(&pn, &lid);
        }
        remember_name(&mut names, &pn, name, 2);
        remember_name(&mut names, &lid, name, 2);
    }
    for push in &history.pushnames {
        let jid = normalize_jid(push.id.as_deref().unwrap_or_default());
        remember_name(
            &mut names,
            &jid,
            push.pushname.as_deref().unwrap_or_default(),
            1,
        );
    }

    let mut records = Vec::new();
    for conversation in &history.conversations {
        let chat_id = normalize_jid(&conversation.id);
        if chat_id.is_empty() {
            continue;
        }
        let is_group = chat_id.ends_with("@g.us");
        let chat_name = conversation
            .name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                conversation
                    .display_name
                    .clone()
                    .filter(|s| !s.trim().is_empty())
            });
        if let Some(name) = chat_name.as_deref() {
            // Group subjects are strong names; direct chat names are push names.
            remember_name(&mut names, &chat_id, name, if is_group { 2 } else { 1 });
        }
        for item in &conversation.messages {
            let Some(web) = item.message.as_option() else {
                continue;
            };
            let Some(key) = web.key.as_option() else {
                continue;
            };
            let Some(message) = web.message.as_option() else {
                continue;
            };
            let Some(Extracted {
                kind,
                mut media,
                text,
                reply_to_id,
                reply_to_sender,
                reply_to_text,
                mentioned,
            }) = extract_content(message, self_ids)
            else {
                continue;
            };
            let Some(wa_id) = key.id.clone().filter(|s| !s.is_empty()) else {
                continue;
            };
            let from_me = key.from_me.unwrap_or(false);
            let sender_id = key
                .participant
                .as_deref()
                .map(normalize_jid)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| chat_id.clone());
            if kind == MediaKind::GroupInvite {
                if let Some(payload) = media.as_mut() {
                    payload.file_sha256 = sender_id.as_bytes().to_vec();
                }
            }
            let push_name = web
                .push_name
                .clone()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            if !from_me {
                if let Some(name) = push_name.as_deref() {
                    remember_name(&mut names, &sender_id, name, 1);
                    if !is_group {
                        remember_name(&mut names, &chat_id, name, 1);
                    }
                }
            }
            let sender_name = if from_me {
                "You".to_string()
            } else if let Some(name) = push_name {
                name
            } else {
                name_from_jid(&sender_id)
            };
            let timestamp = web.message_timestamp.unwrap_or(0) as i64;
            records.push(IncomingRecord {
                chat_id: chat_id.clone(),
                chat_name: chat_name.clone(),
                is_group,
                wa_id,
                sender_id,
                sender_name,
                text,
                timestamp,
                from_me,
                kind,
                media,
                reply_to_id,
                reply_to_sender,
                reply_to_text,
                mentioned,
            });
        }
    }

    let contacts = names
        .into_iter()
        .map(|(jid, (name, priority))| ContactNameRecord {
            jids: vec![jid],
            name,
            priority,
        })
        .collect();

    HistoryBundle {
        records,
        contacts,
        aliases,
        progress,
    }
}

async fn sync_contacts(
    client: Arc<Client>,
    tx: Sender<BackendEvent>,
    ctx: egui::Context,
    chats: Vec<RefreshChat>,
    resync_done: Arc<AtomicBool>,
) {
    // Replaying the app-state collection gives us every saved address-book contact.
    if !resync_done.swap(true, Ordering::SeqCst) {
        let _ = client
            .resync_app_state(
                [WAPatchName::Regular, WAPatchName::RegularLow],
                AppStateResyncMode::Snapshot,
            )
            .await;
    }

    // Group subjects arrive separately from chat history.
    match client.groups().list_participating().await {
        Ok(groups) => {
            let names: Vec<ContactNameRecord> = groups
                .into_iter()
                .filter_map(|group| {
                    let subject = group.subject?.trim().to_string();
                    if subject.is_empty() {
                        return None;
                    }
                    Some(ContactNameRecord {
                        jids: vec![normalize_jid(&group.id.to_string())],
                        name: subject,
                        priority: 2,
                    })
                })
                .collect();
            if !names.is_empty() {
                emit(&tx, &ctx, BackendEvent::ContactNames(names));
            }
        }
        Err(err) => eprintln!("RustWA: group list failed: {err}"),
    }

    // Resolve phone/LID aliases and verified business names for direct chats.
    let mut direct_jids: Vec<Jid> = Vec::new();
    for chat in &chats {
        if chat.is_group {
            continue;
        }
        if let Ok(jid) = chat.chat_id.parse::<Jid>() {
            if !direct_jids.contains(&jid) {
                direct_jids.push(jid);
            }
        }
    }
    for jid in direct_jids.iter().take(80) {
        let _ = client.presence().subscribe(jid.clone()).await;
    }
    for chunk in direct_jids.chunks(40) {
        match client.contacts().get_user_info(chunk).await {
            Ok(info) => {
                let mut pair_list: Vec<(String, String)> = Vec::new();
                let mut names: Vec<ContactNameRecord> = Vec::new();
                for (jid, user) in info {
                    let query = normalize_jid(&jid.to_string());
                    let pn = user
                        .pn_jid
                        .as_ref()
                        .map(|j| normalize_jid(&j.to_string()))
                        .filter(|s| !s.is_empty());
                    let lid = user
                        .lid
                        .as_ref()
                        .map(|j| normalize_jid(&j.to_string()))
                        .filter(|s| !s.is_empty());
                    let mut jids = Vec::new();
                    push_jid(&mut jids, &query);
                    if let Some(pn) = pn.as_deref() {
                        push_jid(&mut jids, pn);
                    }
                    if let Some(lid) = lid.as_deref() {
                        push_jid(&mut jids, lid);
                    }
                    if let (Some(pn), Some(lid)) = (pn.as_deref(), lid.as_deref()) {
                        pair_list.push((pn.to_string(), lid.to_string()));
                    }
                    if let Some(name) = user
                        .verified_name
                        .as_ref()
                        .and_then(|verified| verified.name.as_deref())
                        .map(str::trim)
                        .filter(|name| !name.is_empty())
                    {
                        names.push(ContactNameRecord {
                            jids,
                            name: name.to_string(),
                            priority: 2,
                        });
                    }
                    if let Some(status) = user
                        .status
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        emit(
                            &tx,
                            &ctx,
                            BackendEvent::ContactAbout {
                                chat_id: query.clone(),
                                about: status.to_string(),
                            },
                        );
                    }
                }
                if !pair_list.is_empty() {
                    emit(&tx, &ctx, BackendEvent::ContactAliases(pair_list));
                }
                if !names.is_empty() {
                    emit(&tx, &ctx, BackendEvent::ContactNames(names));
                }
            }
            Err(err) => {
                eprintln!("RustWA: contact info lookup failed: {err}");
            }
        }
        tokio::time::sleep(Duration::from_millis(120)).await;
    }

    // Fetch profile pictures for chats that do not have a cached image yet.
    let mut consecutive_errors = 0u32;
    for chat in chats {
        if !chat.needs_avatar {
            continue;
        }
        let Ok(jid) = chat.chat_id.parse::<Jid>() else {
            continue;
        };
        let target = if chat.is_group {
            ProfilePictureTarget::Group(&jid)
        } else {
            ProfilePictureTarget::Contact(&jid)
        };
        let request = ProfilePictureRequest::new(target, ProfilePictureType::Preview);
        match client.pictures().lookup(request).await {
            Ok(ProfilePictureLookup::Found(picture)) => {
                consecutive_errors = 0;
                let url = picture.url.clone();
                if !url.is_empty() {
                    let bytes = tokio::task::spawn_blocking(move || download_bytes(&url))
                        .await
                        .ok()
                        .flatten();
                    if let Some(bytes) = bytes {
                        emit(
                            &tx,
                            &ctx,
                            BackendEvent::Avatar {
                                chat_id: chat.chat_id.clone(),
                                bytes,
                            },
                        );
                    }
                }
            }
            Ok(_) => {
                consecutive_errors = 0;
            }
            Err(err) => {
                consecutive_errors += 1;
                eprintln!("RustWA: avatar lookup failed for {}: {err}", chat.chat_id);
                if consecutive_errors >= 3 {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    consecutive_errors = 0;
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(140)).await;
    }
    emit(&tx, &ctx, BackendEvent::ContactsDone);
}

/// Look up WhatsApp user info for LID chats/senders and publish aliases and names.
async fn resolve_lid_contacts(
    client: Arc<Client>,
    tx: Sender<BackendEvent>,
    ctx: egui::Context,
    raw_jids: Vec<String>,
    hint: Option<String>,
) {
    let mut jids: Vec<Jid> = Vec::new();
    for raw in raw_jids {
        if let Ok(jid) = raw.parse::<Jid>() {
            if !jids.contains(&jid) {
                jids.push(jid);
            }
        }
    }
    for chunk in jids.chunks(40) {
        let Ok(info) = client.contacts().get_user_info(chunk).await else {
            return;
        };
        let mut pairs: Vec<(String, String)> = Vec::new();
        let mut names: Vec<ContactNameRecord> = Vec::new();
        for (jid, user) in info {
            let query = normalize_jid(&jid.to_string());
            let pn = user
                .pn_jid
                .as_ref()
                .map(|j| normalize_jid(&j.to_string()))
                .filter(|s| !s.is_empty());
            let lid = user
                .lid
                .as_ref()
                .map(|j| normalize_jid(&j.to_string()))
                .filter(|s| !s.is_empty());
            let mut all = Vec::new();
            push_jid(&mut all, &query);
            if let Some(pn) = pn.as_deref() {
                push_jid(&mut all, pn);
            }
            if let Some(lid) = lid.as_deref() {
                push_jid(&mut all, lid);
            }
            if let (Some(pn), Some(lid)) = (pn.as_deref(), lid.as_deref()) {
                pairs.push((pn.to_string(), lid.to_string()));
            }
            let verified = user
                .verified_name
                .as_ref()
                .and_then(|verified| verified.name.as_deref())
                .map(str::trim)
                .filter(|name| !name.is_empty());
            let (name, priority) = match verified {
                Some(name) => (Some(name.to_string()), 2u8),
                None => (
                    hint.clone()
                        .filter(|name| !name.trim().is_empty() && !is_phone_name(name)),
                    1u8,
                ),
            };
            if let Some(name) = name {
                names.push(ContactNameRecord {
                    jids: all,
                    name,
                    priority,
                });
            }
            if let Some(status) = user
                .status
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                emit(
                    &tx,
                    &ctx,
                    BackendEvent::ContactAbout {
                        chat_id: query,
                        about: status.to_string(),
                    },
                );
            }
        }
        if !pairs.is_empty() {
            emit(&tx, &ctx, BackendEvent::ContactAliases(pairs));
        }
        if !names.is_empty() {
            emit(&tx, &ctx, BackendEvent::ContactNames(names));
        }
    }
}

async fn refresh_single_avatar(
    client: Arc<Client>,
    tx: Sender<BackendEvent>,
    ctx: egui::Context,
    chat_id: String,
) {
    let Ok(jid) = chat_id.parse::<Jid>() else {
        return;
    };
    let target = if chat_id.ends_with("@g.us") {
        ProfilePictureTarget::Group(&jid)
    } else {
        ProfilePictureTarget::Contact(&jid)
    };
    let request = ProfilePictureRequest::new(target, ProfilePictureType::Preview);
    if let Ok(ProfilePictureLookup::Found(picture)) = client.pictures().lookup(request).await {
        let url = picture.url.clone();
        if !url.is_empty() {
            let bytes = tokio::task::spawn_blocking(move || download_bytes(&url))
                .await
                .ok()
                .flatten();
            if let Some(bytes) = bytes {
                emit(&tx, &ctx, BackendEvent::Avatar { chat_id, bytes });
            }
        }
    }
}

fn download_bytes(url: &str) -> Option<Vec<u8>> {
    if url.is_empty() {
        return None;
    }
    let mut response = ureq::get(url)
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36",
        )
        .call()
        .ok()?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_vec()
        .ok()?;
    if bytes.is_empty() { None } else { Some(bytes) }
}

fn build_media(
    direct_path: Option<String>,
    media_key: Option<Vec<u8>>,
    file_sha256: Option<Vec<u8>>,
    file_enc_sha256: Option<Vec<u8>>,
    file_length: Option<u64>,
    mime: Option<String>,
    duration: u32,
    width: Option<u32>,
    height: Option<u32>,
) -> MediaPayload {
    MediaPayload {
        direct_path: direct_path.unwrap_or_default(),
        media_key: media_key.unwrap_or_default(),
        file_sha256: file_sha256.unwrap_or_default(),
        file_enc_sha256: file_enc_sha256.unwrap_or_default(),
        file_length: file_length.unwrap_or(0),
        mime: mime.unwrap_or_default(),
        duration,
        width: width.unwrap_or(0),
        height: height.unwrap_or(0),
        audio: None,
    }
}

struct Extracted {
    kind: MediaKind,
    media: Option<MediaPayload>,
    text: String,
    reply_to_id: String,
    reply_to_sender: String,
    reply_to_text: String,
    mentioned: bool,
}

fn self_identities(client: &Client) -> Vec<String> {
    let mut ids = Vec::new();
    if let Some(pn) = client.pn() {
        push_identity(&mut ids, &pn.to_string());
    }
    if let Some(lid) = client.lid() {
        push_identity(&mut ids, &lid.to_string());
    }
    ids
}

fn push_identity(ids: &mut Vec<String>, raw: &str) {
    let jid = normalize_jid(raw);
    if jid.is_empty() {
        return;
    }
    let user = jid.split('@').next().unwrap_or_default().to_string();
    if !ids.contains(&jid) {
        ids.push(jid);
    }
    if !user.is_empty() && !ids.contains(&user) {
        ids.push(user);
    }
}

fn mentions_self(mentioned: &[String], text: &str, self_ids: &[String]) -> bool {
    for raw in mentioned {
        let jid = normalize_jid(raw);
        let user = jid.split('@').next().unwrap_or_default();
        if self_ids.iter().any(|id| id == &jid || id == user) {
            return true;
        }
    }
    for id in self_ids {
        let user = id.split('@').next().unwrap_or(id);
        if user.len() >= 5 && text.contains(&format!("@{user}")) {
            return true;
        }
    }
    false
}

fn quoted_preview(quoted: &wa::Message) -> String {
    let base = quoted.get_base_message();
    if base.image_message.as_option().is_some() {
        return "Photo".to_string();
    }
    if base.sticker_message.as_option().is_some() {
        return "Sticker".to_string();
    }
    if base.audio_message.as_option().is_some() {
        return "Voice message".to_string();
    }
    if base.ptv_message.as_option().is_some() {
        return "Video note".to_string();
    }
    if base.video_message.as_option().is_some() {
        return "Video".to_string();
    }
    if base.group_invite_message.as_option().is_some() {
        return "Group invite".to_string();
    }
    if base.document_message.as_option().is_some() {
        return "Document".to_string();
    }
    if let Some(text) = quoted.text_content() {
        if !text.is_empty() {
            return text.to_string();
        }
    }
    if let Some(caption) = quoted.get_caption() {
        if !caption.is_empty() {
            return caption.to_string();
        }
    }
    "Message".to_string()
}

fn extract_content(message: &wa::Message, self_ids: &[String]) -> Option<Extracted> {
    let (kind, media, text) = extract_body(message)?;
    let mut reply_to_id = String::new();
    let mut reply_to_sender = String::new();
    let mut reply_to_text = String::new();
    let mut mentioned = false;
    if let Some(ctx) = message.context_info() {
        reply_to_id = ctx.stanza_id.clone().unwrap_or_default();
        reply_to_sender = ctx.participant.clone().unwrap_or_default();
        if let Some(quoted) = ctx.quoted_message.as_option() {
            reply_to_text = quoted_preview(quoted);
        }
        mentioned = mentions_self(&ctx.mentioned_jid, &text, self_ids);
    }
    Some(Extracted {
        kind,
        media,
        text,
        reply_to_id,
        reply_to_sender,
        reply_to_text,
        mentioned,
    })
}

fn make_jpeg_thumbnail(path: &str) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    let image = image::load_from_memory(&bytes).ok()?;
    let thumb = image.thumbnail(64, 64);
    let mut out = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 70);
    encoder.encode_image(&thumb).ok()?;
    Some(out)
}

/// Extract display text and media metadata from a decrypted WhatsApp message.
fn extract_body(message: &wa::Message) -> Option<(MediaKind, Option<MediaPayload>, String)> {
    let base = message.get_base_message();
    // Protocol noise and reactions must not appear as "message not shown" bubbles.
    if base.protocol_message.as_option().is_some()
        || base.pin_in_chat_message.as_option().is_some()
        || base.keep_in_chat_message.as_option().is_some()
        || base.reaction_message.as_option().is_some()
        || base.enc_reaction_message.as_option().is_some()
        || base.poll_update_message.as_option().is_some()
        || base.sender_key_distribution_message.as_option().is_some()
        || base
            .fast_ratchet_key_sender_key_distribution_message
            .as_option()
            .is_some()
    {
        return None;
    }
    if let Some(call) = base.call_log_messsage.as_option() {
        let missed = matches!(
            call.call_outcome,
            Some(wa::message::call_log_message::CallOutcome::MISSED)
        );
        let video = call.is_video.unwrap_or(false);
        let text = if missed {
            "📵 Missed call"
        } else if video {
            "📹 Video call"
        } else {
            "📞 Call"
        };
        return Some((MediaKind::Text, None, text.to_string()));
    }
    if let Some(img) = base.image_message.as_option() {
        let caption = img.caption.clone().unwrap_or_default();
        let text = if caption.trim().is_empty() {
            "Photo".to_string()
        } else {
            caption
        };
        let media = build_media(
            img.direct_path.clone(),
            img.media_key.clone(),
            img.file_sha256.clone(),
            img.file_enc_sha256.clone(),
            img.file_length,
            img.mimetype.clone(),
            0,
            img.width,
            img.height,
        );
        return Some((MediaKind::Image, Some(media), text));
    }
    if let Some(sticker) = base.sticker_message.as_option() {
        let mut media = build_media(
            sticker.direct_path.clone(),
            sticker.media_key.clone(),
            sticker.file_sha256.clone(),
            sticker.file_enc_sha256.clone(),
            sticker.file_length,
            sticker.mimetype.clone(),
            0,
            sticker.width,
            sticker.height,
        );
        if let Some(wa::message::sticker_message::Audio::AudioMessage(audio)) = &sticker.audio {
            let audio_payload = build_media(
                audio.direct_path.clone(),
                audio.media_key.clone(),
                audio.file_sha256.clone(),
                audio.file_enc_sha256.clone(),
                audio.file_length,
                audio.mimetype.clone(),
                audio.seconds.unwrap_or(0),
                None,
                None,
            );
            if !audio_payload.direct_path.is_empty() && !audio_payload.media_key.is_empty() {
                media.audio = Some(Box::new(audio_payload));
            }
        }
        return Some((MediaKind::Sticker, Some(media), "Sticker".to_string()));
    }
    if let Some(audio) = base.audio_message.as_option() {
        let ptt = audio.ptt.unwrap_or(false);
        let media = build_media(
            audio.direct_path.clone(),
            audio.media_key.clone(),
            audio.file_sha256.clone(),
            audio.file_enc_sha256.clone(),
            audio.file_length,
            audio.mimetype.clone(),
            audio.seconds.unwrap_or(0),
            None,
            None,
        );
        let label = if ptt { "Voice message" } else { "Audio" };
        return Some((MediaKind::Voice, Some(media), label.to_string()));
    }
    let ptv = base.ptv_message.as_option();
    if let Some(video) = base.video_message.as_option().or(ptv) {
        let caption = video.caption.clone().unwrap_or_default();
        let is_note = base.video_message.as_option().is_none() && ptv.is_some();
        let text = if caption.trim().is_empty() {
            if is_note {
                String::new()
            } else {
                "Video".to_string()
            }
        } else {
            caption
        };
        let media = build_media(
            video.direct_path.clone(),
            video.media_key.clone(),
            video.file_sha256.clone(),
            video.file_enc_sha256.clone(),
            video.file_length,
            video.mimetype.clone(),
            video.seconds.unwrap_or(0),
            video.width,
            video.height,
        );
        let kind = if is_note {
            MediaKind::VideoNote
        } else {
            MediaKind::Video
        };
        return Some((kind, Some(media), text));
    }
    if let Some(doc) = base.document_message.as_option() {
        let caption = doc.caption.clone().unwrap_or_default();
        let name = doc.file_name.clone().unwrap_or_default();
        let text = if !caption.trim().is_empty() {
            caption
        } else if !name.trim().is_empty() {
            format!("Document: {name}")
        } else {
            "Document".to_string()
        };
        let media = build_media(
            doc.direct_path.clone(),
            doc.media_key.clone(),
            doc.file_sha256.clone(),
            doc.file_enc_sha256.clone(),
            doc.file_length,
            doc.mimetype.clone(),
            0,
            None,
            None,
        );
        return Some((MediaKind::Document, Some(media), text));
    }
    if let Some(invite) = base.group_invite_message.as_option() {
        let group_jid = invite.group_jid.clone().unwrap_or_default();
        let code = invite.invite_code.clone().unwrap_or_default();
        let expiration = invite.invite_expiration.unwrap_or(0);
        let group_name = invite.group_name.clone().unwrap_or_default();
        let caption = invite.caption.clone().unwrap_or_default();
        let media = MediaPayload {
            direct_path: group_jid,
            media_key: code.into_bytes(),
            file_sha256: Vec::new(),
            file_enc_sha256: group_name.into_bytes(),
            file_length: expiration.max(0) as u64,
            mime: "group_invite".to_string(),
            duration: 0,
            width: 0,
            height: 0,
            audio: None,
        };
        return Some((MediaKind::GroupInvite, Some(media), caption));
    }
    if let Some(text) = message.text_content() {
        if !text.is_empty() {
            return Some((MediaKind::Text, None, text.to_string()));
        }
    }
    if let Some(caption) = message.get_caption() {
        if !caption.is_empty() {
            return Some((MediaKind::Text, None, caption.to_string()));
        }
    }
    // Unwrap common containers so their content is shown instead of a placeholder.
    if let Some(edited) = base.edited_message.as_option() {
        if let Some(inner) = edited.message.as_option() {
            if let Some(found) = extract_body(inner) {
                return Some(found);
            }
        }
    }
    if let Some(poll) = base.poll_creation_message.as_option() {
        let name = poll.name.clone().unwrap_or_default();
        let text = if name.trim().is_empty() {
            "Poll".to_string()
        } else {
            format!("Poll: {name}")
        };
        return Some((MediaKind::Text, None, text));
    }
    if let Some(event) = base.event_message.as_option() {
        let name = event.name.clone().unwrap_or_default();
        let text = if name.trim().is_empty() {
            "Event".to_string()
        } else {
            format!("Event: {name}")
        };
        return Some((MediaKind::Text, None, text));
    }
    if base.live_location_message.as_option().is_some() {
        return Some((MediaKind::Text, None, "Live location".to_string()));
    }
    if base.location_message.as_option().is_some() {
        return Some((MediaKind::Text, None, "Location".to_string()));
    }
    if base.contact_message.as_option().is_some()
        || base.contacts_array_message.as_option().is_some()
    {
        return Some((MediaKind::Text, None, "Contact".to_string()));
    }
    Some((
        MediaKind::Text,
        None,
        "Message not supported".to_string(),
    ))
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
async fn download_media(
    client: Arc<Client>,
    tx: Sender<BackendEvent>,
    ctx: egui::Context,
    media_dir: PathBuf,
    semaphore: Arc<tokio::sync::Semaphore>,
    chat_id: String,
    wa_id: String,
    kind: MediaKind,
    payload: MediaPayload,
    sender_id: String,
    from_me: bool,
) {
    let media_type = match kind {
        MediaKind::Image => MediaType::Image,
        MediaKind::Sticker => MediaType::Sticker,
        MediaKind::Voice => MediaType::Ptt,
        MediaKind::Video | MediaKind::VideoNote => MediaType::Video,
        MediaKind::Document => MediaType::Document,
        MediaKind::Text | MediaKind::GroupInvite => return,
    };
    let _permit = semaphore.acquire_owned().await.ok();
    let mut params = match DownloadParams::encrypted(
        payload.direct_path.clone(),
        &payload.media_key,
        &payload.file_sha256,
        &payload.file_enc_sha256,
        payload.file_length,
        media_type,
    ) {
        Ok(params) => params,
        Err(err) => {
            emit(
                &tx,
                &ctx,
                BackendEvent::MediaFailed {
                    chat_id,
                    wa_id,
                    error: err.to_string(),
                },
            );
            return;
        }
    };
    let mut first_try = client.download(&params, DownloadLimits::default()).await;
    if first_try.is_err() {
        // Media links can expire. Ask WhatsApp to re-upload the file, then retry once.
        if payload.media_key.len() == 32 {
            if let (Ok(chat_jid), Ok(key_arr), Ok(message_id)) = (
                chat_id.parse::<Jid>(),
                <[u8; 32]>::try_from(payload.media_key.as_slice()),
                MessageId::new(wa_id.clone()),
            ) {
                let sender_jid = sender_id.parse::<Jid>().ok();
                let sender_ref = if from_me { None } else { sender_jid.as_ref() };
                if let Ok(target) = MessageRef::new(&chat_jid, message_id, sender_ref, from_me) {
                    let request = MediaReuploadRequest {
                        target,
                        media_key: &key_arr,
                    };
                    if client.media_reupload().request(&request).await.is_ok() {
                        if let Ok(refreshed) = DownloadParams::encrypted(
                            payload.direct_path.clone(),
                            &payload.media_key,
                            &payload.file_sha256,
                            &payload.file_enc_sha256,
                            payload.file_length,
                            media_type,
                        ) {
                            params = refreshed;
                            first_try = client.download(&params, DownloadLimits::default()).await;
                        }
                    }
                }
            }
        }
    }
    match first_try {
        Ok(bytes) => {
            let file_name = media_file_name(&wa_id, &payload.mime, kind);
            let _ = std::fs::create_dir_all(&media_dir);
            let mut audio_file: Option<String> = None;
            if kind == MediaKind::Sticker {
                if let Some(audio) = payload.audio.as_deref() {
                    if !audio.direct_path.is_empty() {
                        if let Ok(audio_params) = DownloadParams::encrypted(
                            audio.direct_path.clone(),
                            &audio.media_key,
                            &audio.file_sha256,
                            &audio.file_enc_sha256,
                            audio.file_length,
                            MediaType::Ptt,
                        ) {
                            if let Ok(audio_bytes) = client
                                .download(&audio_params, DownloadLimits::default())
                                .await
                            {
                                let audio_name = media_file_name(
                                    &format!("{wa_id}:audio"),
                                    &audio.mime,
                                    MediaKind::Voice,
                                );
                                if std::fs::write(media_dir.join(&audio_name), &audio_bytes).is_ok()
                                {
                                    audio_file = Some(audio_name);
                                }
                            }
                        }
                    }
                }
            }
            match std::fs::write(media_dir.join(&file_name), &bytes) {
                Ok(()) => emit(
                    &tx,
                    &ctx,
                    BackendEvent::MediaReady {
                        chat_id,
                        wa_id,
                        file_name,
                        audio_file,
                    },
                ),
                Err(err) => emit(
                    &tx,
                    &ctx,
                    BackendEvent::MediaFailed {
                        chat_id,
                        wa_id,
                        error: format!("Could not save media: {err}"),
                    },
                ),
            }
        }
        Err(err) => emit(
            &tx,
            &ctx,
            BackendEvent::MediaFailed {
                chat_id,
                wa_id,
                error: err.to_string(),
            },
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_group_invite_message() {
        let mut invite = wa::message::GroupInviteMessage::default();
        invite.group_jid = Some("123456789@g.us".to_string());
        invite.invite_code = Some("INVITE42".to_string());
        invite.invite_expiration = Some(1_700_000_000);
        invite.group_name = Some("Team RustWA".to_string());
        invite.caption = Some("Join the group".to_string());
        let mut message = wa::Message::default();
        message.group_invite_message = whatsapp_rust::waproto::protobuf::MessageField::some(invite);
        let (kind, media, text) = extract_body(&message).expect("group invite");
        assert_eq!(kind, MediaKind::GroupInvite);
        assert_eq!(text, "Join the group");
        let media = media.expect("media payload");
        assert_eq!(media.direct_path, "123456789@g.us");
        assert_eq!(String::from_utf8_lossy(&media.media_key), "INVITE42");
        assert_eq!(
            String::from_utf8_lossy(&media.file_enc_sha256),
            "Team RustWA"
        );
        assert_eq!(media.file_length, 1_700_000_000);
    }

    #[test]
    fn extracts_video_note_kind() {
        let mut video = wa::message::VideoMessage::default();
        video.direct_path = Some("ptv-path".to_string());
        let mut message = wa::Message::default();
        message.ptv_message = whatsapp_rust::waproto::protobuf::MessageField::some(video);
        let (kind, _media, text) = extract_body(&message).expect("video note");
        assert_eq!(kind, MediaKind::VideoNote);
        assert_eq!(text, "");
    }
}
