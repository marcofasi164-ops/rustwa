use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

use crate::model::{Chat, MediaKind, MediaPayload, Message, MessageStatus};

/// A contact name row, keyed by any JID alias of the contact.
#[derive(Clone, Debug)]
pub struct ContactRow {
    pub jid: String,
    pub name: String,
    pub priority: u8,
}

/// Local SQLite store for chats, messages and app settings.
/// This database is separate from the WhatsApp protocol session database.
pub struct Store {
    conn: Connection,
    path: PathBuf,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Could not create data directory {}", parent.display()))?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("Could not open database {}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS chats (
                id           TEXT PRIMARY KEY,
                name         TEXT NOT NULL,
                phone        TEXT NOT NULL DEFAULT '',
                is_group     INTEGER NOT NULL DEFAULT 0,
                color        INTEGER NOT NULL DEFAULT 0,
                unread       INTEGER NOT NULL DEFAULT 0,
                pinned       INTEGER NOT NULL DEFAULT 0,
                archived     INTEGER NOT NULL DEFAULT 0,
                muted        INTEGER NOT NULL DEFAULT 0,
                locked       INTEGER NOT NULL DEFAULT 0,
                last_preview TEXT NOT NULL DEFAULT '',
                last_time    INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS messages (
                id          TEXT PRIMARY KEY,
                chat_id     TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
                wa_id       TEXT NOT NULL DEFAULT '',
                sender_id   TEXT NOT NULL DEFAULT '',
                sender_name TEXT NOT NULL DEFAULT '',
                text        TEXT NOT NULL,
                timestamp   INTEGER NOT NULL,
                from_me     INTEGER NOT NULL DEFAULT 0,
                status      TEXT NOT NULL DEFAULT 'sent',
                reply_to_id TEXT NOT NULL DEFAULT '',
                reply_to_sender TEXT NOT NULL DEFAULT '',
                reply_to_text TEXT NOT NULL DEFAULT '',
                mentioned   INTEGER NOT NULL DEFAULT 0,
                reactions   TEXT NOT NULL DEFAULT '[]',
                deleted     INTEGER NOT NULL DEFAULT 0,
                audio_path  TEXT NOT NULL DEFAULT '',
                audio_direct_path TEXT NOT NULL DEFAULT '',
                audio_media_key BLOB,
                audio_file_sha256 BLOB,
                audio_file_enc_sha256 BLOB,
                audio_file_length INTEGER NOT NULL DEFAULT 0,
                audio_mime TEXT NOT NULL DEFAULT '',
                audio_duration INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_messages_chat_time
                ON messages(chat_id, timestamp);
            CREATE INDEX IF NOT EXISTS idx_messages_wa
                ON messages(wa_id) WHERE wa_id <> '';
            CREATE INDEX IF NOT EXISTS idx_messages_sender
                ON messages(sender_id);
            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS contacts (
                jid        TEXT PRIMARY KEY,
                name       TEXT NOT NULL DEFAULT '',
                priority   INTEGER NOT NULL DEFAULT 0,
                updated_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS contact_aliases (
                a TEXT NOT NULL,
                b TEXT NOT NULL,
                PRIMARY KEY (a, b)
            );
            CREATE TABLE IF NOT EXISTS avatars (
                chat_id    TEXT PRIMARY KEY,
                file       TEXT NOT NULL DEFAULT '',
                picture_id TEXT NOT NULL DEFAULT '',
                updated_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS favorite_stickers (
                filehash       TEXT PRIMARY KEY,
                file_name      TEXT NOT NULL DEFAULT '',
                direct_path    TEXT NOT NULL DEFAULT '',
                media_key      BLOB,
                file_sha256    BLOB,
                file_enc_sha256 BLOB,
                file_length    INTEGER NOT NULL DEFAULT 0,
                mime           TEXT NOT NULL DEFAULT '',
                width          INTEGER NOT NULL DEFAULT 0,
                height         INTEGER NOT NULL DEFAULT 0
            );
            "#,
        )?;
        if !Self::has_column(&conn, "chats", "locked")? {
            conn.execute_batch("ALTER TABLE chats ADD COLUMN locked INTEGER NOT NULL DEFAULT 0")?;
        }
        // Add media columns to databases created by older versions of RustWA.
        for ddl in [
            "kind TEXT NOT NULL DEFAULT 'text'",
            "mime TEXT NOT NULL DEFAULT ''",
            "duration INTEGER NOT NULL DEFAULT 0",
            "media_path TEXT NOT NULL DEFAULT ''",
            "direct_path TEXT NOT NULL DEFAULT ''",
            "media_key BLOB",
            "file_sha256 BLOB",
            "file_enc_sha256 BLOB",
            "file_length INTEGER NOT NULL DEFAULT 0",
            "width INTEGER NOT NULL DEFAULT 0",
            "height INTEGER NOT NULL DEFAULT 0",
            "reply_to_id TEXT NOT NULL DEFAULT ''",
            "reply_to_sender TEXT NOT NULL DEFAULT ''",
            "reply_to_text TEXT NOT NULL DEFAULT ''",
            "mentioned INTEGER NOT NULL DEFAULT 0",
            "reactions TEXT NOT NULL DEFAULT '[]'",
            "deleted INTEGER NOT NULL DEFAULT 0",
            "audio_path TEXT NOT NULL DEFAULT ''",
            "audio_direct_path TEXT NOT NULL DEFAULT ''",
            "audio_media_key BLOB",
            "audio_file_sha256 BLOB",
            "audio_file_enc_sha256 BLOB",
            "audio_file_length INTEGER NOT NULL DEFAULT 0",
            "audio_mime TEXT NOT NULL DEFAULT ''",
            "audio_duration INTEGER NOT NULL DEFAULT 0",
        ] {
            let name = ddl.split_whitespace().next().unwrap_or_default();
            if !Self::has_column(&conn, "messages", name)? {
                conn.execute_batch(&format!("ALTER TABLE messages ADD COLUMN {ddl}"))?;
            }
        }
        Ok(Self {
            conn,
            path: path.to_path_buf(),
        })
    }

    fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool> {
        let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let name: String = row.get(1)?;
            if name == column {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load_chats(&self) -> Result<Vec<Chat>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, phone, is_group, color, unread, pinned, archived, muted,
                    last_preview, last_time, locked
             FROM chats",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Chat {
                id: row.get(0)?,
                name: row.get(1)?,
                phone: row.get(2)?,
                is_group: row.get::<_, i64>(3)? != 0,
                color: row.get::<_, i64>(4)? as u8,
                unread: row.get::<_, i64>(5)? as u32,
                pinned: row.get::<_, i64>(6)? != 0,
                archived: row.get::<_, i64>(7)? != 0,
                muted: row.get::<_, i64>(8)? != 0,
                last_preview: row.get(9)?,
                last_time: row.get(10)?,
                locked: row.get::<_, i64>(11)? != 0,
            })
        })?;
        let mut chats = Vec::new();
        for row in rows {
            chats.push(row?);
        }
        Ok(chats)
    }

    pub fn save_chat(&self, chat: &Chat) -> Result<()> {
        self.conn.execute(
            "INSERT INTO chats (id, name, phone, is_group, color, unread, pinned, archived, muted,
                                last_preview, last_time, locked)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                phone = excluded.phone,
                is_group = excluded.is_group,
                color = excluded.color,
                unread = excluded.unread,
                pinned = excluded.pinned,
                archived = excluded.archived,
                muted = excluded.muted,
                last_preview = excluded.last_preview,
                last_time = excluded.last_time,
                locked = excluded.locked",
            params![
                chat.id,
                chat.name,
                chat.phone,
                chat.is_group as i64,
                chat.color as i64,
                chat.unread as i64,
                chat.pinned as i64,
                chat.archived as i64,
                chat.muted as i64,
                chat.last_preview,
                chat.last_time,
                chat.locked as i64,
            ],
        )?;
        Ok(())
    }

    /// Insert a message. Returns false when the message is already stored.
    /// Existing placeholder messages are enriched with media metadata when a re-sync provides it.
    pub fn insert_message(&self, msg: &Message) -> Result<bool> {
        if !msg.wa_id.is_empty() {
            let existing: Option<String> = self
                .conn
                .query_row(
                    "SELECT id FROM messages WHERE wa_id = ?1 AND wa_id <> '' LIMIT 1",
                    params![msg.wa_id],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(id) = existing {
                if msg.kind != MediaKind::Text {
                    self.enrich_message(&self.conn, &id, msg)?;
                }
                return Ok(false);
            }
        }
        let (
            mime,
            duration,
            direct_path,
            media_key,
            file_sha256,
            file_enc_sha256,
            file_length,
            width,
            height,
        ) = message_media_values(msg);
        let (
            reactions,
            deleted,
            audio_direct_path,
            audio_media_key,
            audio_file_sha256,
            audio_file_enc_sha256,
            audio_file_length,
            audio_mime,
            audio_duration,
        ) = message_extra_values(msg);
        let changed = self.conn.execute(
            "INSERT OR IGNORE INTO messages
                (id, chat_id, wa_id, sender_id, sender_name, text, timestamp, from_me, status,
                 kind, mime, duration, media_path, direct_path, media_key, file_sha256,
                 file_enc_sha256, file_length, width, height,
                 reply_to_id, reply_to_sender, reply_to_text, mentioned,
                 reactions, deleted, audio_path, audio_direct_path, audio_media_key,
                 audio_file_sha256, audio_file_enc_sha256, audio_file_length, audio_mime, audio_duration)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
                     ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20,
                     ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34)",
            params![
                msg.id,
                msg.chat_id,
                msg.wa_id,
                msg.sender_id,
                msg.sender_name,
                msg.text,
                msg.timestamp,
                msg.from_me as i64,
                msg.status.as_str(),
                msg.kind.as_str(),
                mime,
                duration,
                msg.media_path,
                direct_path,
                media_key,
                file_sha256,
                file_enc_sha256,
                file_length,
                width,
                height,
                msg.reply_to_id,
                msg.reply_to_sender,
                msg.reply_to_text,
                msg.mentioned as i64,
                reactions,
                deleted,
                msg.audio_path,
                audio_direct_path,
                audio_media_key,
                audio_file_sha256,
                audio_file_enc_sha256,
                audio_file_length,
                audio_mime,
                audio_duration,
            ],
        )?;
        Ok(changed > 0)
    }

    fn enrich_message(&self, conn: &Connection, id: &str, msg: &Message) -> Result<()> {
        let (
            mime,
            duration,
            direct_path,
            media_key,
            file_sha256,
            file_enc_sha256,
            file_length,
            width,
            height,
        ) = message_media_values(msg);
        conn.execute(
            "UPDATE messages SET
                text = ?1, kind = ?2, mime = ?3, duration = ?4, direct_path = ?5,
                media_key = ?6, file_sha256 = ?7, file_enc_sha256 = ?8, file_length = ?9,
                width = ?10, height = ?11
             WHERE id = ?12",
            params![
                msg.text,
                msg.kind.as_str(),
                mime,
                duration,
                direct_path,
                media_key,
                file_sha256,
                file_enc_sha256,
                file_length,
                width,
                height,
                id,
            ],
        )?;
        Ok(())
    }

    /// Link a downloaded media file to a message.
    pub fn update_media_path(&self, wa_id: &str, media_path: &str) -> Result<()> {
        if wa_id.is_empty() {
            return Ok(());
        }
        self.conn.execute(
            "UPDATE messages SET media_path = ?1 WHERE wa_id = ?2 AND wa_id <> ''",
            params![media_path, wa_id],
        )?;
        Ok(())
    }

    /// Link a downloaded sticker audio file to a message.
    pub fn update_audio_path(&self, wa_id: &str, audio_path: &str) -> Result<()> {
        if wa_id.is_empty() {
            return Ok(());
        }
        self.conn.execute(
            "UPDATE messages SET audio_path = ?1 WHERE wa_id = ?2 AND wa_id <> ''",
            params![audio_path, wa_id],
        )?;
        Ok(())
    }

    /// Replace the stored reactions of a message.
    pub fn set_reactions(&self, wa_id: &str, reactions: &[(String, String)]) -> Result<()> {
        if wa_id.is_empty() {
            return Ok(());
        }
        let json = serde_json::to_string(reactions).unwrap_or_else(|_| "[]".to_string());
        self.conn.execute(
            "UPDATE messages SET reactions = ?1 WHERE wa_id = ?2 AND wa_id <> ''",
            params![json, wa_id],
        )?;
        Ok(())
    }

    /// Remove a message from local storage only.
    pub fn delete_message_local(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM messages WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Mark a message as deleted for everyone and clear its content.
    pub fn mark_message_deleted(&self, wa_id: &str) -> Result<()> {
        if wa_id.is_empty() {
            return Ok(());
        }
        self.conn.execute(
            "UPDATE messages SET text = 'This message was deleted', kind = 'text', deleted = 1,
                mime = '', direct_path = '', media_key = NULL, file_sha256 = NULL,
                file_enc_sha256 = NULL, file_length = 0, width = 0, height = 0,
                media_path = '', audio_path = '', audio_direct_path = '',
                audio_media_key = NULL, audio_file_sha256 = NULL, audio_file_enc_sha256 = NULL,
                audio_file_length = 0, audio_mime = '', audio_duration = 0, reactions = '[]'
             WHERE wa_id = ?1 AND wa_id <> ''",
            params![wa_id],
        )?;
        Ok(())
    }

    /// Apply a delivery/read receipt without ever downgrading a newer state.
    pub fn upgrade_status_by_wa(&self, wa_id: &str, status: MessageStatus) -> Result<()> {
        if wa_id.is_empty() {
            return Ok(());
        }
        const RANK: &str = "CASE status WHEN 'pending' THEN 0 WHEN 'sent' THEN 1 \
            WHEN 'delivered' THEN 2 WHEN 'read' THEN 3 ELSE 1 END";
        let sql = format!(
            "UPDATE messages SET status = ?1 WHERE wa_id = ?2 AND wa_id <> '' AND {RANK} < ?3"
        );
        let new_rank = status_rank(status);
        self.conn
            .execute(&sql, params![status.as_str(), wa_id, new_rank])?;
        Ok(())
    }

    /// Insert many messages in one transaction. Returns one flag per input message.
    /// Used for history sync so a large batch does not commit once per message.
    pub fn insert_messages_batch(&self, msgs: &[Message]) -> Result<Vec<bool>> {
        let mut flags = Vec::with_capacity(msgs.len());
        if msgs.is_empty() {
            return Ok(flags);
        }
        let tx = self.conn.unchecked_transaction()?;
        {
            let mut insert = tx.prepare(
                "INSERT OR IGNORE INTO messages
                    (id, chat_id, wa_id, sender_id, sender_name, text, timestamp, from_me, status,
                     kind, mime, duration, media_path, direct_path, media_key, file_sha256,
                     file_enc_sha256, file_length, width, height,
                     reply_to_id, reply_to_sender, reply_to_text, mentioned,
                     reactions, deleted, audio_path, audio_direct_path, audio_media_key,
                     audio_file_sha256, audio_file_enc_sha256, audio_file_length, audio_mime, audio_duration)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
                         ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20,
                         ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34)",
            )?;
            for msg in msgs {
                if !msg.wa_id.is_empty() {
                    let exists: Option<String> = tx
                        .query_row(
                            "SELECT id FROM messages WHERE wa_id = ?1 AND wa_id <> '' LIMIT 1",
                            params![msg.wa_id],
                            |row| row.get(0),
                        )
                        .optional()?;
                    if let Some(id) = exists {
                        if msg.kind != MediaKind::Text {
                            self.enrich_message(&tx, &id, msg)?;
                        }
                        flags.push(false);
                        continue;
                    }
                }
                let (
                    mime,
                    duration,
                    direct_path,
                    media_key,
                    file_sha256,
                    file_enc_sha256,
                    file_length,
                    width,
                    height,
                ) = message_media_values(msg);
                let (
                    reactions,
                    deleted,
                    audio_direct_path,
                    audio_media_key,
                    audio_file_sha256,
                    audio_file_enc_sha256,
                    audio_file_length,
                    audio_mime,
                    audio_duration,
                ) = message_extra_values(msg);
                let changed = insert.execute(params![
                    msg.id,
                    msg.chat_id,
                    msg.wa_id,
                    msg.sender_id,
                    msg.sender_name,
                    msg.text,
                    msg.timestamp,
                    msg.from_me as i64,
                    msg.status.as_str(),
                    msg.kind.as_str(),
                    mime,
                    duration,
                    msg.media_path,
                    direct_path,
                    media_key,
                    file_sha256,
                    file_enc_sha256,
                    file_length,
                    width,
                    height,
                    msg.reply_to_id,
                    msg.reply_to_sender,
                    msg.reply_to_text,
                    msg.mentioned as i64,
                    reactions,
                    deleted,
                    msg.audio_path,
                    audio_direct_path,
                    audio_media_key,
                    audio_file_sha256,
                    audio_file_enc_sha256,
                    audio_file_length,
                    audio_mime,
                    audio_duration,
                ])?;
                flags.push(changed > 0);
            }
        }
        tx.commit()?;
        Ok(flags)
    }

    pub fn has_wa_id(&self, wa_id: &str) -> Result<bool> {
        if wa_id.is_empty() {
            return Ok(false);
        }
        let found: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM messages WHERE wa_id = ?1 AND wa_id <> '' LIMIT 1",
                params![wa_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }

    /// Update the delivery state after WhatsApp accepts a message.
    pub fn mark_sent(
        &self,
        local_id: &str,
        wa_id: Option<&str>,
        status: MessageStatus,
    ) -> Result<()> {
        if let Some(wa_id) = wa_id.filter(|v| !v.is_empty()) {
            // The server echo can already be stored under the WhatsApp id.
            let echo_exists: Option<String> = self
                .conn
                .query_row(
                    "SELECT id FROM messages WHERE wa_id = ?1 AND wa_id <> '' AND id <> ?2 LIMIT 1",
                    params![wa_id, local_id],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(echo_id) = echo_exists {
                self.conn.execute(
                    "DELETE FROM messages WHERE id = ?1 AND (wa_id = '' OR wa_id IS NULL)",
                    params![local_id],
                )?;
                self.conn.execute(
                    "UPDATE messages SET status = ?1 WHERE id = ?2",
                    params![status.as_str(), echo_id],
                )?;
                return Ok(());
            }
            self.conn.execute(
                "UPDATE messages SET wa_id = ?1, status = ?2 WHERE id = ?3",
                params![wa_id, status.as_str(), local_id],
            )?;
        } else {
            self.conn.execute(
                "UPDATE messages SET status = ?1 WHERE id = ?2",
                params![status.as_str(), local_id],
            )?;
        }
        Ok(())
    }

    /// Update a message that was found by its WhatsApp id (for example, a server echo).
    pub fn update_status_by_wa(&self, wa_id: &str, status: MessageStatus) -> Result<()> {
        if wa_id.is_empty() {
            return Ok(());
        }
        self.conn.execute(
            "UPDATE messages SET status = ?1 WHERE wa_id = ?2 AND wa_id <> ''",
            params![status.as_str(), wa_id],
        )?;
        Ok(())
    }

    pub fn load_messages(&self, chat_id: &str, limit: u32) -> Result<Vec<Message>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, chat_id, wa_id, sender_id, sender_name, text, timestamp, from_me, status,
                    kind, mime, duration, media_path, direct_path, media_key, file_sha256,
                    file_enc_sha256, file_length, width, height,
                    reply_to_id, reply_to_sender, reply_to_text, mentioned,
                    reactions, deleted, audio_path, audio_direct_path, audio_media_key,
                    audio_file_sha256, audio_file_enc_sha256, audio_file_length, audio_mime, audio_duration
             FROM (
                SELECT id, chat_id, wa_id, sender_id, sender_name, text, timestamp, from_me, status,
                       kind, mime, duration, media_path, direct_path, media_key, file_sha256,
                       file_enc_sha256, file_length, width, height,
                       reply_to_id, reply_to_sender, reply_to_text, mentioned,
                       reactions, deleted, audio_path, audio_direct_path, audio_media_key,
                       audio_file_sha256, audio_file_enc_sha256, audio_file_length, audio_mime, audio_duration,
                       rowid AS rid
                FROM messages
                WHERE chat_id = ?1
                ORDER BY timestamp DESC, rid DESC
                LIMIT ?2
             )
             ORDER BY timestamp ASC, rid ASC",
        )?;
        let rows = stmt.query_map(params![chat_id, limit], |row| {
            let status: String = row.get(8)?;
            let kind: String = row.get(9)?;
            let mime: String = row.get(10)?;
            let duration: i64 = row.get(11)?;
            let media_path: String = row.get(12)?;
            let direct_path: String = row.get(13)?;
            let media_key: Vec<u8> = row.get::<_, Option<Vec<u8>>>(14)?.unwrap_or_default();
            let file_sha256: Vec<u8> = row.get::<_, Option<Vec<u8>>>(15)?.unwrap_or_default();
            let file_enc_sha256: Vec<u8> = row.get::<_, Option<Vec<u8>>>(16)?.unwrap_or_default();
            let file_length: i64 = row.get(17)?;
            let width: i64 = row.get(18)?;
            let height: i64 = row.get(19)?;
            let reply_to_id: String = row.get(20)?;
            let reply_to_sender: String = row.get(21)?;
            let reply_to_text: String = row.get(22)?;
            let mentioned: bool = row.get::<_, i64>(23)? != 0;
            let reactions_json: String = row.get(24).unwrap_or_else(|_| "[]".to_string());
            let reactions: Vec<(String, String)> =
                serde_json::from_str(&reactions_json).unwrap_or_default();
            let deleted: bool = row.get::<_, i64>(25).unwrap_or(0) != 0;
            let audio_path: String = row.get(26).unwrap_or_default();
            let audio_direct_path: String = row.get(27).unwrap_or_default();
            let audio_media_key: Vec<u8> = row.get::<_, Option<Vec<u8>>>(28)?.unwrap_or_default();
            let audio_file_sha256: Vec<u8> = row.get::<_, Option<Vec<u8>>>(29)?.unwrap_or_default();
            let audio_file_enc_sha256: Vec<u8> =
                row.get::<_, Option<Vec<u8>>>(30)?.unwrap_or_default();
            let audio_file_length: i64 = row.get(31).unwrap_or(0);
            let audio_mime: String = row.get(32).unwrap_or_default();
            let audio_duration: i64 = row.get(33).unwrap_or(0);
            let kind = MediaKind::from_db(&kind);
            let audio = if !audio_direct_path.is_empty() && !audio_media_key.is_empty() {
                Some(Box::new(MediaPayload {
                    direct_path: audio_direct_path,
                    media_key: audio_media_key,
                    file_sha256: audio_file_sha256,
                    file_enc_sha256: audio_file_enc_sha256,
                    file_length: audio_file_length.max(0) as u64,
                    mime: audio_mime,
                    duration: audio_duration.max(0) as u32,
                    width: 0,
                    height: 0,
                    audio: None,
                }))
            } else {
                None
            };
            let media = if kind != MediaKind::Text || !direct_path.is_empty() {
                Some(MediaPayload {
                    direct_path,
                    media_key,
                    file_sha256,
                    file_enc_sha256,
                    file_length: file_length.max(0) as u64,
                    mime,
                    duration: duration.max(0) as u32,
                    width: width.max(0) as u32,
                    height: height.max(0) as u32,
                    audio,
                })
            } else {
                None
            };
            Ok(Message {
                id: row.get(0)?,
                chat_id: row.get(1)?,
                wa_id: row.get(2)?,
                sender_id: row.get(3)?,
                sender_name: row.get(4)?,
                text: row.get(5)?,
                timestamp: row.get(6)?,
                from_me: row.get::<_, i64>(7)? != 0,
                status: MessageStatus::from_db(&status),
                kind,
                media,
                media_path,
                reply_to_id,
                reply_to_sender,
                reply_to_text,
                mentioned,
                reactions,
                deleted,
                audio_path,
            })
        })?;
        let mut msgs = Vec::new();
        for row in rows {
            msgs.push(row?);
        }
        Ok(msgs)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let value = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value)
    }

    pub fn is_empty(&self) -> Result<bool> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM chats", [], |row| row.get(0))?;
        Ok(count == 0)
    }

    // ----- contacts and avatars -------------------------------------------------

    pub fn load_contact_names(&self) -> Result<Vec<ContactRow>> {
        let mut stmt = self
            .conn
            .prepare("SELECT jid, name, priority FROM contacts WHERE name <> ''")?;
        let rows = stmt.query_map([], |row| {
            Ok(ContactRow {
                jid: row.get(0)?,
                name: row.get(1)?,
                priority: row.get::<_, i64>(2)? as u8,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Store a contact name for every JID alias in the connected component.
    /// A higher priority name (address book = 2) is never replaced by a lower one (push name = 1).
    pub fn upsert_contact_name(
        &self,
        jids: &[String],
        name: &str,
        priority: u8,
    ) -> Result<Vec<ContactRow>> {
        let name = name.trim();
        let mut seeds: Vec<String> = jids
            .iter()
            .map(|jid| jid.trim().to_string())
            .filter(|jid| !jid.is_empty())
            .collect();
        seeds.sort();
        seeds.dedup();
        if seeds.is_empty() || name.is_empty() {
            return Ok(Vec::new());
        }
        let now = crate::model::now_secs();
        let tx = self.conn.unchecked_transaction()?;
        for a in &seeds {
            for b in &seeds {
                if a != b {
                    tx.execute(
                        "INSERT OR IGNORE INTO contact_aliases (a, b) VALUES (?1, ?2)",
                        params![a, b],
                    )?;
                }
            }
        }
        let component = Self::contact_component_on(&tx, &seeds)?;
        let mut existing: Vec<(String, i64, i64)> = Vec::new();
        for jid in &component {
            if let Some(row) = tx
                .query_row(
                    "SELECT name, priority, updated_at FROM contacts WHERE jid = ?1",
                    params![jid],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, i64>(1)?,
                            row.get::<_, i64>(2)?,
                        ))
                    },
                )
                .optional()?
            {
                existing.push(row);
            }
        }
        // A higher-priority saved name wins. On equal priority the newest event wins.
        let mut winner: Option<(String, i64)> = None;
        for (old_name, old_priority, _) in &existing {
            if !old_name.trim().is_empty() && *old_priority > priority as i64 {
                if winner.as_ref().is_none_or(|(_, p)| *old_priority > *p) {
                    winner = Some((old_name.clone(), *old_priority));
                }
            }
        }
        let (final_name, final_priority) =
            winner.unwrap_or_else(|| (name.to_string(), priority as i64));
        let mut rows = Vec::with_capacity(component.len());
        for jid in &component {
            tx.execute(
                "INSERT INTO contacts (jid, name, priority, updated_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(jid) DO UPDATE SET name = excluded.name, priority = excluded.priority,
                    updated_at = excluded.updated_at",
                params![jid, final_name, final_priority, now],
            )?;
            rows.push(ContactRow {
                jid: jid.clone(),
                name: final_name.clone(),
                priority: final_priority as u8,
            });
        }
        tx.commit()?;
        Ok(rows)
    }

    /// Link phone-number and LID aliases, then share the best known name across them.
    pub fn link_contact_aliases(&self, pairs: &[(String, String)]) -> Result<Vec<ContactRow>> {
        let mut seeds: Vec<String> = Vec::new();
        for (a, b) in pairs {
            let a = a.trim();
            let b = b.trim();
            if !a.is_empty() && !b.is_empty() && a != b {
                seeds.push(a.to_string());
                seeds.push(b.to_string());
            }
        }
        if seeds.is_empty() {
            return Ok(Vec::new());
        }
        seeds.sort();
        seeds.dedup();
        let now = crate::model::now_secs();
        let tx = self.conn.unchecked_transaction()?;
        for (a, b) in pairs {
            let a = a.trim();
            let b = b.trim();
            if a.is_empty() || b.is_empty() || a == b {
                continue;
            }
            tx.execute(
                "INSERT OR IGNORE INTO contact_aliases (a, b) VALUES (?1, ?2)",
                params![a, b],
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO contact_aliases (a, b) VALUES (?1, ?2)",
                params![b, a],
            )?;
        }
        let mut rows = Vec::new();
        let mut processed: BTreeSet<String> = BTreeSet::new();
        for seed in &seeds {
            if processed.contains(seed) {
                continue;
            }
            let component = Self::contact_component_on(&tx, &[seed.clone()])?;
            for jid in &component {
                processed.insert(jid.clone());
            }
            let mut best: Option<(String, i64, i64)> = None;
            for jid in &component {
                if let Some(row) = tx
                    .query_row(
                        "SELECT name, priority, updated_at FROM contacts WHERE jid = ?1",
                        params![jid],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, i64>(1)?,
                                row.get::<_, i64>(2)?,
                            ))
                        },
                    )
                    .optional()?
                {
                    if row.0.trim().is_empty() {
                        continue;
                    }
                    let better = match &best {
                        None => true,
                        Some((_, p, u)) => row.1 > *p || (row.1 == *p && row.2 > *u),
                    };
                    if better {
                        best = Some(row);
                    }
                }
            }
            if let Some((name, priority, _)) = best {
                for jid in &component {
                    tx.execute(
                        "INSERT INTO contacts (jid, name, priority, updated_at) VALUES (?1, ?2, ?3, ?4)
                         ON CONFLICT(jid) DO UPDATE SET name = excluded.name, priority = excluded.priority,
                            updated_at = excluded.updated_at",
                        params![jid, name, priority, now],
                    )?;
                    rows.push(ContactRow {
                        jid: jid.clone(),
                        name: name.clone(),
                        priority: priority as u8,
                    });
                }
            }
        }
        tx.commit()?;
        Ok(rows)
    }

    fn contact_component_on(conn: &Connection, seeds: &[String]) -> Result<Vec<String>> {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<String> = seeds.to_vec();
        while let Some(jid) = stack.pop() {
            if !seen.insert(jid.clone()) {
                continue;
            }
            let mut stmt = conn.prepare(
                "SELECT b FROM contact_aliases WHERE a = ?1
                 UNION SELECT a FROM contact_aliases WHERE b = ?1",
            )?;
            let rows = stmt.query_map(params![jid], |row| row.get::<_, String>(0))?;
            for row in rows {
                stack.push(row?);
            }
        }
        Ok(seen.into_iter().collect())
    }

    pub fn update_sender_name(&self, sender_id: &str, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Ok(());
        }
        self.conn.execute(
            "UPDATE messages SET sender_name = ?1 WHERE sender_id = ?2 AND from_me = 0",
            params![name, sender_id],
        )?;
        Ok(())
    }

    pub fn load_contact_alias_pairs(&self) -> Result<Vec<(String, String)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT a, b FROM contact_aliases WHERE a <> b")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        out.sort();
        out.dedup();
        Ok(out)
    }

    pub fn merge_chat_into(&self, primary: &str, duplicate: &str) -> Result<()> {
        if primary == duplicate || primary.is_empty() || duplicate.is_empty() {
            return Ok(());
        }
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE messages SET chat_id = ?1 WHERE chat_id = ?2",
            params![primary, duplicate],
        )?;
        tx.execute("DELETE FROM avatars WHERE chat_id = ?1", params![duplicate])?;
        tx.execute("DELETE FROM chats WHERE id = ?1", params![duplicate])?;
        tx.commit()?;
        Ok(())
    }

    pub fn avatar_file(&self, chat_id: &str) -> Result<Option<String>> {
        let found: Option<String> = self
            .conn
            .query_row(
                "SELECT file FROM avatars WHERE chat_id = ?1 AND file <> ''",
                params![chat_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(found)
    }

    pub fn save_avatar(&self, chat_id: &str, file: &str, picture_id: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO avatars (chat_id, file, picture_id, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(chat_id) DO UPDATE SET file = excluded.file,
                picture_id = excluded.picture_id, updated_at = excluded.updated_at",
            params![chat_id, file, picture_id, crate::model::now_secs()],
        )?;
        Ok(())
    }

    pub fn remove_avatar(&self, chat_id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM avatars WHERE chat_id = ?1", params![chat_id])?;
        Ok(())
    }

    // ----- favorite stickers ----------------------------------------------------

    pub fn load_favorite_stickers(&self) -> Result<Vec<crate::model::FavoriteSticker>> {
        let mut stmt = self.conn.prepare(
            "SELECT filehash, file_name, direct_path, media_key, file_sha256, file_enc_sha256,
                    file_length, mime, width, height
             FROM favorite_stickers ORDER BY rowid ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let media_key: Vec<u8> = row.get::<_, Option<Vec<u8>>>(3)?.unwrap_or_default();
            let file_sha256: Vec<u8> = row.get::<_, Option<Vec<u8>>>(4)?.unwrap_or_default();
            let file_enc_sha256: Vec<u8> = row.get::<_, Option<Vec<u8>>>(5)?.unwrap_or_default();
            let file_length: i64 = row.get(6)?;
            let width: i64 = row.get(8)?;
            let height: i64 = row.get(9)?;
            Ok(crate::model::FavoriteSticker {
                filehash: row.get(0)?,
                file_name: row.get(1)?,
                payload: MediaPayload {
                    direct_path: row.get(2)?,
                    media_key,
                    file_sha256,
                    file_enc_sha256,
                    file_length: file_length.max(0) as u64,
                    mime: row.get(7)?,
                    duration: 0,
                    width: width.max(0) as u32,
                    height: height.max(0) as u32,
                    audio: None,
                },
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn save_favorite_sticker(&self, sticker: &crate::model::FavoriteSticker) -> Result<()> {
        let p = &sticker.payload;
        self.conn.execute(
            "INSERT INTO favorite_stickers
                (filehash, file_name, direct_path, media_key, file_sha256, file_enc_sha256,
                 file_length, mime, width, height)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(filehash) DO UPDATE SET
                file_name = CASE WHEN excluded.file_name <> '' THEN excluded.file_name ELSE favorite_stickers.file_name END,
                direct_path = excluded.direct_path,
                media_key = excluded.media_key,
                file_sha256 = excluded.file_sha256,
                file_enc_sha256 = excluded.file_enc_sha256,
                file_length = excluded.file_length,
                mime = excluded.mime,
                width = excluded.width,
                height = excluded.height",
            params![
                sticker.filehash,
                sticker.file_name,
                p.direct_path,
                p.media_key,
                p.file_sha256,
                p.file_enc_sha256,
                p.file_length.min(i64::MAX as u64) as i64,
                p.mime,
                p.width as i64,
                p.height as i64,
            ],
        )?;
        Ok(())
    }

    pub fn update_favorite_sticker_file(&self, filehash: &str, file_name: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE favorite_stickers SET file_name = ?1 WHERE filehash = ?2",
            params![file_name, filehash],
        )?;
        Ok(())
    }

    pub fn remove_favorite_sticker(&self, filehash: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM favorite_stickers WHERE filehash = ?1",
            params![filehash],
        )?;
        Ok(())
    }
}

fn status_rank(status: MessageStatus) -> i64 {
    match status {
        MessageStatus::Pending => 0,
        MessageStatus::Sent => 1,
        MessageStatus::Delivered => 2,
        MessageStatus::Read => 3,
        MessageStatus::Failed => 1,
    }
}

type MediaValues = (
    String,
    i64,
    String,
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    i64,
    i64,
    i64,
);

fn message_media_values(msg: &Message) -> MediaValues {
    let media = msg.media.as_ref();
    (
        media.map(|m| m.mime.clone()).unwrap_or_default(),
        media.map(|m| m.duration as i64).unwrap_or(0),
        media.map(|m| m.direct_path.clone()).unwrap_or_default(),
        media.map(|m| m.media_key.clone()).unwrap_or_default(),
        media.map(|m| m.file_sha256.clone()).unwrap_or_default(),
        media.map(|m| m.file_enc_sha256.clone()).unwrap_or_default(),
        media
            .map(|m| m.file_length.min(i64::MAX as u64) as i64)
            .unwrap_or(0),
        media.map(|m| m.width as i64).unwrap_or(0),
        media.map(|m| m.height as i64).unwrap_or(0),
    )
}

type ExtraValues = (
    String,
    i64,
    String,
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    i64,
    String,
    i64,
);

fn message_extra_values(msg: &Message) -> ExtraValues {
    let audio = msg.media.as_ref().and_then(|m| m.audio.as_deref());
    (
        serde_json::to_string(&msg.reactions).unwrap_or_else(|_| "[]".to_string()),
        msg.deleted as i64,
        audio.map(|m| m.direct_path.clone()).unwrap_or_default(),
        audio.map(|m| m.media_key.clone()).unwrap_or_default(),
        audio.map(|m| m.file_sha256.clone()).unwrap_or_default(),
        audio.map(|m| m.file_enc_sha256.clone()).unwrap_or_default(),
        audio
            .map(|m| m.file_length.min(i64::MAX as u64) as i64)
            .unwrap_or(0),
        audio.map(|m| m.mime.clone()).unwrap_or_default(),
        audio.map(|m| m.duration as i64).unwrap_or(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(name: &str) -> (Store, PathBuf) {
        let path =
            std::env::temp_dir().join(format!("rustwa_test_{}_{}.db", std::process::id(), name));
        let _ = std::fs::remove_file(&path);
        let store = Store::open(&path).expect("open temp store");
        (store, path)
    }

    fn cleanup(path: &Path) {
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{}", path.display(), suffix));
        }
    }

    fn msg(id: &str, wa_id: &str, ts: i64) -> Message {
        Message {
            id: id.to_string(),
            chat_id: "c1".to_string(),
            wa_id: wa_id.to_string(),
            sender_id: "s".to_string(),
            sender_name: "Sam".to_string(),
            text: format!("text {id}"),
            timestamp: ts,
            from_me: false,
            status: MessageStatus::Sent,
            kind: MediaKind::Text,
            media: None,
            media_path: String::new(),
            reply_to_id: String::new(),
            reply_to_sender: String::new(),
            reply_to_text: String::new(),
            mentioned: false,
            reactions: Vec::new(),
            deleted: false,
            audio_path: String::new(),
        }
    }

    #[test]
    fn batch_insert_dedupes_and_loads_in_time_order() {
        let (store, path) = temp_store("batch");
        let chat = Chat::new("c1".to_string(), "Sam".to_string(), "+1".to_string(), false);
        store.save_chat(&chat).unwrap();

        let batch = vec![
            msg("w1", "w1", 200),
            msg("w2", "w2", 100),
            msg("dup", "w1", 300),
            msg("local-1", "", 150),
        ];
        let flags = store.insert_messages_batch(&batch).unwrap();
        assert_eq!(flags, vec![true, true, false, true]);

        let loaded = store.load_messages("c1", 50).unwrap();
        let ids: Vec<&str> = loaded.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec!["w2", "local-1", "w1"]);

        let again = store
            .insert_messages_batch(&[msg("w1", "w1", 200)])
            .unwrap();
        assert_eq!(again, vec![false]);
        cleanup(&path);
    }

    #[test]
    fn echo_replaces_pending_local_message() {
        let (store, path) = temp_store("echo");
        let chat = Chat::new("c1".to_string(), "Sam".to_string(), "+1".to_string(), false);
        store.save_chat(&chat).unwrap();

        let mut local = msg("local-9", "", 400);
        local.from_me = true;
        local.status = MessageStatus::Pending;
        store.insert_message(&local).unwrap();

        let mut echo = msg("w9", "w9", 400);
        echo.from_me = true;
        store.insert_message(&echo).unwrap();
        store
            .mark_sent("local-9", Some("w9"), MessageStatus::Sent)
            .unwrap();

        let loaded = store.load_messages("c1", 50).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, "w9");
        assert_eq!(loaded[0].status, MessageStatus::Sent);
        cleanup(&path);
    }

    #[test]
    fn media_metadata_roundtrips_and_enriches_placeholders() {
        let (store, path) = temp_store("media");
        let chat = Chat::new("c1".to_string(), "Sam".to_string(), "+1".to_string(), false);
        store.save_chat(&chat).unwrap();

        let placeholder = msg("w-img", "w-img", 100);
        let mut placeholder = placeholder;
        placeholder.text = "Photo".to_string();
        store.insert_message(&placeholder).unwrap();

        let mut image = msg("w-img", "w-img", 100);
        image.text = "Look at this".to_string();
        image.kind = MediaKind::Image;
        image.media = Some(MediaPayload {
            direct_path: "/v/t62.1-16/abc".to_string(),
            media_key: vec![7; 32],
            file_sha256: vec![8; 32],
            file_enc_sha256: vec![9; 32],
            file_length: 12345,
            mime: "image/jpeg".to_string(),
            duration: 0,
            width: 800,
            height: 600,
            audio: None,
        });
        let flags = store.insert_messages_batch(&[image]).unwrap();
        assert_eq!(flags, vec![false]);
        store.update_media_path("w-img", "abc.jpg").unwrap();

        let loaded = store.load_messages("c1", 50).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].kind, MediaKind::Image);
        assert_eq!(loaded[0].text, "Look at this");
        assert_eq!(loaded[0].media_path, "abc.jpg");
        let media = loaded[0].media.as_ref().expect("media metadata");
        assert_eq!(media.direct_path, "/v/t62.1-16/abc");
        assert_eq!(media.media_key, vec![7; 32]);
        assert_eq!(media.width, 800);
        cleanup(&path);
    }

    #[test]
    fn receipts_only_upgrade_status() {
        let (store, path) = temp_store("receipts");
        let chat = Chat::new("c1".to_string(), "Sam".to_string(), "+1".to_string(), false);
        store.save_chat(&chat).unwrap();
        let mut sent = msg("w1", "w1", 100);
        sent.from_me = true;
        sent.status = MessageStatus::Sent;
        store.insert_message(&sent).unwrap();

        store
            .upgrade_status_by_wa("w1", MessageStatus::Delivered)
            .unwrap();
        assert_eq!(
            store.load_messages("c1", 10).unwrap()[0].status,
            MessageStatus::Delivered
        );
        store
            .upgrade_status_by_wa("w1", MessageStatus::Sent)
            .unwrap();
        assert_eq!(
            store.load_messages("c1", 10).unwrap()[0].status,
            MessageStatus::Delivered
        );
        store
            .upgrade_status_by_wa("w1", MessageStatus::Read)
            .unwrap();
        assert_eq!(
            store.load_messages("c1", 10).unwrap()[0].status,
            MessageStatus::Read
        );
        cleanup(&path);
    }
}
