use anyhow::Result;

use crate::model::{Chat, MediaKind, Message, MessageStatus, now_secs};
use crate::store::Store;

/// Seed the demo database with a few realistic conversations.
/// Demo data is local only and never touches the WhatsApp session.
pub fn seed_demo(store: &Store) -> Result<Vec<Chat>> {
    if !store.is_empty()? {
        return store.load_chats();
    }

    let now = now_secs();
    let day = 86_400;

    let mut maya = Chat::new("demo:maya", "Maya Chen", "+1 415 555 0132", false);
    maya.pinned = true;
    maya.last_preview = "See you there 👋".to_string();
    maya.last_time = now - 420;
    store.save_chat(&maya)?;
    let maya_msgs = [
        (
            false,
            "Maya Chen",
            "Did you see the new Rust release? 🚀",
            now - day - 5400,
            MessageStatus::Read,
        ),
        (
            true,
            "You",
            "Yes! 1.100 landed. The toolchain keeps getting better.",
            now - day - 5300,
            MessageStatus::Read,
        ),
        (
            false,
            "Maya Chen",
            "We should build something with it.",
            now - day - 5200,
            MessageStatus::Read,
        ),
        (
            true,
            "You",
            "Already on it. A native desktop app, no Electron.",
            now - day - 5100,
            MessageStatus::Read,
        ),
        (
            false,
            "Maya Chen",
            "Send me a screenshot when it runs!",
            now - 900,
            MessageStatus::Read,
        ),
        (
            true,
            "You",
            "Deal. Coffee tomorrow?",
            now - 780,
            MessageStatus::Read,
        ),
        (
            false,
            "Maya Chen",
            "9:30 at the usual place ☕",
            now - 520,
            MessageStatus::Read,
        ),
        (
            true,
            "You",
            "See you there 👋",
            now - 420,
            MessageStatus::Read,
        ),
    ];
    insert_demo_messages(store, "demo:maya", &maya_msgs, "d-maya")?;

    let mut design = Chat::new("demo:design", "Design Crew", "", true);
    design.last_preview = "Priya Nair: Windows first, then Linux. Both are in CI.".to_string();
    design.last_time = now - 660;
    design.unread = 2;
    store.save_chat(&design)?;
    let design_msgs = [
        (
            false,
            "Leo Martins",
            "New chat bubbles are in. The green is perfect.",
            now - 3600,
            MessageStatus::Read,
        ),
        (
            false,
            "Maya Chen",
            "Love the wallpaper texture too.",
            now - 3300,
            MessageStatus::Read,
        ),
        (
            true,
            "You",
            "Shipping the dark theme next.",
            now - 3000,
            MessageStatus::Read,
        ),
        (
            false,
            "Leo Martins",
            "Can we get a Linux build today?",
            now - 900,
            MessageStatus::Delivered,
        ),
        (
            false,
            "Priya Nair",
            "Windows first, then Linux. Both are in CI.",
            now - 660,
            MessageStatus::Delivered,
        ),
    ];
    insert_demo_messages(store, "demo:design", &design_msgs, "d-design")?;

    let mut alex = Chat::new("demo:alex", "Alex Rivera", "+1 212 555 0178", false);
    alex.last_preview = "Call me when you're free.".to_string();
    alex.last_time = now - 2100;
    alex.unread = 1;
    store.save_chat(&alex)?;
    let alex_msgs = [
        (
            true,
            "You",
            "Pushed the release build. It starts in under a second.",
            now - 4000,
            MessageStatus::Read,
        ),
        (
            false,
            "Alex Rivera",
            "That is fast. How big is the binary?",
            now - 3400,
            MessageStatus::Read,
        ),
        (
            true,
            "You",
            "Small enough to fit on a floppy. Almost.",
            now - 3000,
            MessageStatus::Delivered,
        ),
        (
            false,
            "Alex Rivera",
            "Call me when you're free.",
            now - 2100,
            MessageStatus::Delivered,
        ),
    ];
    insert_demo_messages(store, "demo:alex", &alex_msgs, "d-alex")?;

    let mut family = Chat::new("demo:family", "Family", "", true);
    family.last_preview = "Mom: Sunday lunch at 1?".to_string();
    family.last_time = now - day - 1200;
    store.save_chat(&family)?;
    let family_msgs = [
        (
            false,
            "Dad",
            "Who is bringing dessert?",
            now - day - 2400,
            MessageStatus::Read,
        ),
        (
            true,
            "You",
            "I will bring the apple pie.",
            now - day - 2200,
            MessageStatus::Read,
        ),
        (
            false,
            "Mom",
            "Perfect. Don't be late!",
            now - day - 1800,
            MessageStatus::Read,
        ),
        (
            false,
            "Mom",
            "Sunday lunch at 1?",
            now - day - 1200,
            MessageStatus::Read,
        ),
    ];
    insert_demo_messages(store, "demo:family", &family_msgs, "d-family")?;

    let mut builders = Chat::new("demo:rust-builders", "Rust Builders", "", true);
    builders.archived = true;
    builders.last_preview = "Sam: The release profile with LTO is worth it.".to_string();
    builders.last_time = now - 4 * day;
    store.save_chat(&builders)?;
    let builders_msgs = [
        (
            false,
            "Sam",
            "Do you optimize release builds with LTO?",
            now - 4 * day - 300,
            MessageStatus::Read,
        ),
        (
            true,
            "You",
            "Yes. LTO plus one codegen unit.",
            now - 4 * day - 120,
            MessageStatus::Read,
        ),
        (
            false,
            "Sam",
            "The release profile with LTO is worth it.",
            now - 4 * day,
            MessageStatus::Read,
        ),
    ];
    insert_demo_messages(store, "demo:rust-builders", &builders_msgs, "d-builders")?;

    let mut priya = Chat::new("demo:priya", "Priya Nair", "+44 20 7946 0958", false);
    priya.last_preview = "Thanks for the notes! I'll review them tonight.".to_string();
    priya.last_time = now - 3 * day;
    store.save_chat(&priya)?;
    let priya_msgs = [
        (
            true,
            "You",
            "Sent over the design notes.",
            now - 3 * day - 600,
            MessageStatus::Read,
        ),
        (
            false,
            "Priya Nair",
            "Thanks for the notes! I'll review them tonight.",
            now - 3 * day,
            MessageStatus::Read,
        ),
    ];
    insert_demo_messages(store, "demo:priya", &priya_msgs, "d-priya")?;

    store.load_chats()
}

fn insert_demo_messages(
    store: &Store,
    chat_id: &str,
    rows: &[(bool, &str, &str, i64, MessageStatus)],
    prefix: &str,
) -> Result<()> {
    for (idx, (from_me, sender, text, ts, status)) in rows.iter().enumerate() {
        let msg = Message {
            id: format!("{prefix}-{idx}"),
            chat_id: chat_id.to_string(),
            wa_id: String::new(),
            sender_id: if *from_me {
                "me".into()
            } else {
                format!("demo:{sender}")
            },
            sender_name: (*sender).to_string(),
            text: (*text).to_string(),
            timestamp: *ts,
            from_me: *from_me,
            status: *status,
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
        };
        store.insert_message(&msg)?;
    }
    Ok(())
}

/// Local scripted replies so the demo can be used without linking an account.
/// Returns (sender name, message text).
pub fn demo_reply(chat: &Chat, turn: usize) -> (String, String) {
    let dm_replies = [
        "That's neat! Tell me more.",
        "Sounds good to me 👍",
        "Haha, fair enough.",
        "I'll check it and get back to you.",
        "Perfect. Talk soon!",
    ];
    let group_members: &[&str] = match chat.id.as_str() {
        "demo:design" => &["Leo Martins", "Maya Chen", "Priya Nair"],
        "demo:family" => &["Mom", "Dad"],
        "demo:rust-builders" => &["Sam", "Priya Nair"],
        _ => &["Alex", "Sam", "Riley"],
    };
    let group_replies = [
        "Good point. I agree.",
        "Nice! Let's do it.",
        "I can take a look at that.",
        "Adding it to the list.",
        "That made my day 😄",
    ];
    if chat.is_group {
        let sender = group_members[turn % group_members.len()];
        let text = group_replies[turn % group_replies.len()];
        (sender.to_string(), text.to_string())
    } else {
        let text = dm_replies[turn % dm_replies.len()];
        (chat.name.clone(), text.to_string())
    }
}
