use super::ui::{
    Icon, centered_pill, draw_avatar, draw_avatar_image, draw_brand_logo, draw_check_mark,
    draw_icon, draw_qr_code, icon_button, list_time, paint_soft_pattern, pill_button,
};
use super::*;
use crate::model::{color_for_id, format_clock, format_day_separator, name_from_jid, now_secs};
use crate::theme::{self, Palette, alpha, avatar_colors, bold, c, regular};

use chrono::{Local, TimeZone};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Label, Layout, Margin, Panel, Pos2,
    Rect, RichText, ScrollArea, Sense, Shape, Spinner, Stroke, TextEdit, Ui, vec2,
};

const RAIL_WIDTH: f32 = 66.0;
const EMOJIS: &[&str] = &[
    "😀", "😃", "😄", "😁", "😆", "😅", "😂", "🤣", "😊", "😇", "🙂", "😉", "😍", "🥰", "😘", "😋",
    "😜", "🤪", "🤗", "🤔", "🤭", "😐", "😴", "🥱", "😎", "🤩", "🥳", "😢", "😭", "😡", "🤯", "😱",
    "👍", "👎", "👌", "🙏", "👏", "🙌", "🤝", "💪", "👋", "✌", "🤞", "🫶", "❤", "🧡", "💛", "💚",
    "💙", "💜", "🖤", "💔", "💯", "🔥", "⭐", "✨", "🎉", "🎊", "🎁", "🎂", "☕", "🍕", "🍺", "🥂",
    "✅", "❌", "⚠", "❓", "❗", "💡", "📌", "📷", "📹", "🎵", "🎧", "🔊", "🚀", "⚽", "🏆", "🌍",
    "🌞", "🌙", "☀", "🌧", "🌈", "🐶", "🐱", "🌸", "💐", "💰", "📱", "💻", "👍", "🙏", "👀", "🤙",
];

#[derive(Clone, Copy)]
enum RowAction {
    Pin,
    Archive,
    MarkRead,
    MarkUnread,
    ToggleBlock,
    Lock,
}

enum BubbleAction {
    Copy(String),
    PlayVoice(String),
    Download(String),
    OpenFile(String),
    PlayStickerAudio(String),
    React(String, String),
    Reply(String),
    Edit(String),
    DeleteLocal(String),
    DeleteEveryone(String),
    SaveMedia(String, MediaKind),
    OpenImage(String),
    OpenLink(String),
    PinMessage(String, bool),
    JoinGroupInvite {
        group_jid: String,
        code: String,
        expiration: i64,
        admin_jid: String,
    },
}

impl RustwaApp {
    pub(crate) fn render_main(&mut self, root: &mut Ui) {
        let p = self.pal();
        self.render_update_banner(root, &p);
        let total = root.available_width();
        let list_width = ((total - RAIL_WIDTH) * 0.315).clamp(296.0, 388.0);

        Panel::left("rustwa_rail")
            .exact_size(RAIL_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(p.rail))
            .show(root, |ui| {
                self.render_rail(ui, &p);
            });

        Panel::left("rustwa_chat_list")
            .exact_size(list_width)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(p.panel))
            .show(root, |ui| {
                self.render_chat_list(ui, &p);
                let x = ui.max_rect().right() - 0.5;
                ui.painter().line_segment(
                    [
                        Pos2::new(x, ui.max_rect().top()),
                        Pos2::new(x, ui.max_rect().bottom()),
                    ],
                    Stroke::new(1.0, p.border),
                );
            });

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(p.chat_bg))
            .show(root, |ui| {
                self.render_central(ui, &p);
            });
    }

    // ----- left navigation rail -------------------------------------------------

    fn render_rail(&mut self, ui: &mut Ui, p: &Palette) {
        let mut nav_change: Option<NavTab> = None;
        let mut open_stickers = false;
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            ui.add_space(14.0);
            let (logo_rect, _) = ui.allocate_exact_size(vec2(42.0, 42.0), Sense::hover());
            draw_brand_logo(ui.painter(), logo_rect.center(), 40.0, p.accent);
            ui.add_space(18.0);

            if icon_button(
                ui,
                Icon::Chats,
                44.0,
                self.nav == NavTab::Chats && !self.settings_open,
                p,
                self.tr("nav_chats"),
            ) {
                nav_change = Some(NavTab::Chats);
            }
            ui.add_space(4.0);
            let unread_total: u32 = self
                .chats
                .iter()
                .filter(|chat| !chat.archived && (!chat.locked || self.show_locked))
                .map(|chat| chat.unread)
                .sum();
            let unread_tip = if unread_total > 0 {
                format!("{} ({unread_total})", self.tr("nav_unread"))
            } else {
                self.tr("nav_unread").to_string()
            };
            if icon_button(
                ui,
                Icon::Unread,
                44.0,
                self.nav == NavTab::Unread && !self.settings_open,
                p,
                &unread_tip,
            ) {
                nav_change = Some(NavTab::Unread);
            }
            ui.add_space(4.0);
            if icon_button(
                ui,
                Icon::Archived,
                44.0,
                self.nav == NavTab::Archived && !self.settings_open,
                p,
                self.tr("nav_archived"),
            ) {
                nav_change = Some(NavTab::Archived);
            }
            ui.add_space(4.0);
            if icon_button(
                ui,
                Icon::Clock,
                44.0,
                self.nav == NavTab::Status && !self.settings_open,
                p,
                self.tr("nav_status"),
            ) {
                nav_change = Some(NavTab::Status);
            }
            ui.add_space(4.0);
            if icon_button(
                ui,
                Icon::Sticker,
                44.0,
                self.sticker_picker_open,
                p,
                self.tr("nav_stickers"),
            ) {
                open_stickers = true;
            }
            if self.password_is_set() && self.chats.iter().any(|chat| chat.locked) {
                ui.add_space(4.0);
                let tip = self.tr("locked_chats");
                if icon_button(ui, Icon::Lock, 44.0, self.show_locked, p, tip) {
                    if self.show_locked {
                        self.show_locked = false;
                        if self
                            .selected
                            .as_deref()
                            .and_then(|id| self.chats.iter().find(|chat| chat.id == id))
                            .is_some_and(|chat| chat.locked)
                        {
                            self.selected = None;
                        }
                    } else {
                        self.locked_prompt_open = true;
                        self.locked_prompt_input.clear();
                        self.locked_prompt_error = None;
                    }
                }
            }

            let reserve = 150.0;
            let spacer = (ui.available_height() - reserve).max(6.0);
            ui.add_space(spacer);

            let theme_tip = if self.dark {
                self.tr("nav_theme_light")
            } else {
                self.tr("nav_theme_dark")
            };
            if icon_button(ui, Icon::Theme, 40.0, false, p, theme_tip) {
                self.toggle_theme();
            }
            ui.add_space(2.0);
            if icon_button(
                ui,
                Icon::Settings,
                40.0,
                self.settings_open,
                p,
                self.tr("nav_settings"),
            ) {
                self.settings_open = true;
            }
            ui.add_space(8.0);
            let (avatar_rect, avatar_resp) =
                ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
            let avatar_resp = avatar_resp
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(self.tr("nav_profile"));
            draw_avatar(
                ui.painter(),
                avatar_rect.center(),
                16.0,
                "You",
                5,
                Some(p.panel),
            );
            if avatar_resp.clicked() {
                self.settings_open = true;
            }
            ui.add_space(14.0);
        });

        if let Some(tab) = nav_change {
            self.nav = tab;
            self.settings_open = false;
        }
        if open_stickers {
            self.sticker_picker_open = true;
            self.emoji_open = false;
            self.retry_missing_stickers();
        }
    }

    // ----- chat list ------------------------------------------------------------

    fn render_chat_list(&mut self, ui: &mut Ui, p: &Palette) {
        let mut open_new = false;
        let mut open_group = false;
        let mut toggle_theme = false;
        let list_width = ui.available_width();
        if self.nav == NavTab::Status {
            self.render_status_list(ui, p);
            return;
        }

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(self.tr("chats"))
                        .font(bold(23.0))
                        .color(p.heading),
                );
                ui.horizontal(|ui| {
                    let (dot_color, status_line) = match self.mode {
                        Mode::Demo => (p.accent, self.tr("demo_status").to_string()),
                        Mode::Live => {
                            let dot = if self.history_syncing {
                                p.accent
                            } else {
                                match self.connection {
                                    ConnectionState::Connected => p.online,
                                    ConnectionState::Failed | ConnectionState::Disconnected => {
                                        p.danger
                                    }
                                    _ => c(0xF2B33D),
                                }
                            };
                            let label = if self.history_syncing {
                                match self.history_progress {
                                    Some(progress) => {
                                        format!("{} {progress}%", self.tr("syncing"))
                                    }
                                    None => self.tr("syncing").to_string(),
                                }
                            } else {
                                format!("WhatsApp · {}", self.connection.label())
                            };
                            (dot, label)
                        }
                        Mode::Onboarding => (p.muted, self.tr("not_linked").to_string()),
                    };
                    let (r, _) = ui.allocate_exact_size(vec2(10.0, 12.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.5, dot_color);
                    ui.label(
                        RichText::new(status_line)
                            .font(regular(12.0))
                            .color(p.muted),
                    );
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.0);
                if icon_button(ui, Icon::Plus, 36.0, false, p, self.tr("new_chat")) {
                    open_new = true;
                }
                ui.add_space(2.0);
                if icon_button(ui, Icon::Chats, 36.0, false, p, self.tr("new_group")) {
                    open_group = true;
                }
                ui.add_space(2.0);
                if icon_button(ui, Icon::Theme, 36.0, false, p, self.tr("toggle_theme")) {
                    toggle_theme = true;
                }
            });
        });

        ui.add_space(10.0);
        let search_outer = (list_width - 28.0).max(120.0);
        ui.horizontal(|ui| {
            ui.add_space(14.0);
                                let search_hint = self.tr("search_placeholder");
                    Frame::new()
                        .fill(p.input_bg)
                        .corner_radius(20)
                        .inner_margin(Margin::symmetric(12, 7))
                        .show(ui, |ui| {
                            ui.set_width(search_outer - 24.0);
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                                draw_icon(ui.painter(), Icon::Search, r.center(), 16.0, p.muted, 1.6);
                                ui.add_space(2.0);
                                ui.add(
                                    TextEdit::singleline(&mut self.search)
                                        .frame(Frame::NONE)
                                        .font(regular(14.5))
                                        .text_color(p.heading)
                                        .hint_text(search_hint)
                                        .desired_width(ui.available_width()),
                                );
                            });
                        });
        });

        ui.add_space(9.0);
        let result_count = self.filtered_indices().len();
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            if filter_chip(ui, self.tr("all"), self.filter == ChatFilter::All, p) {
                self.filter = ChatFilter::All;
            }
            if filter_chip(ui, self.tr("groups"), self.filter == ChatFilter::Groups, p) {
                self.filter = ChatFilter::Groups;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(14.0);
                let label = if result_count == 1 {
                    self.tr("chats_one").to_string()
                } else {
                    self.tf("chats_many", &[("n", &result_count.to_string())])
                };
                ui.label(RichText::new(label).font(regular(12.0)).color(p.faint));
            });
        });

        ui.add_space(9.0);
        let line_y = ui.cursor().min.y;
        let rect = ui.max_rect();
        ui.painter().line_segment(
            [
                Pos2::new(rect.left(), line_y),
                Pos2::new(rect.right(), line_y),
            ],
            Stroke::new(1.0, p.border),
        );

        let indices = self.filtered_indices();
        let selected = self.selected.clone();
        let typing = self.typing_chat.clone();
        let typing_chats = self.typing_chats.clone();
        let now = now_secs();
        let empty_title;
        let empty_detail;
        match self.nav {
            NavTab::Chats if !self.search.trim().is_empty() => {
                empty_title = self.tr("no_chats_found");
                empty_detail = self.tr("no_chats_found_detail");
            }
            NavTab::Chats => {
                empty_title = self.tr("no_chats_yet");
                empty_detail = self.tr("no_chats_yet_detail");
            }
            NavTab::Unread => {
                empty_title = self.tr("caught_up");
                empty_detail = self.tr("caught_up_detail");
            }
            NavTab::Archived => {
                empty_title = self.tr("no_archived");
                empty_detail = self.tr("no_archived_detail");
            }
            NavTab::Status => {
                empty_title = "No status updates";
                empty_detail = "Recent status updates appear here.";
            }
        }
        let mut open_id: Option<String> = None;
        let mut row_action: Option<(usize, RowAction)> = None;

        ScrollArea::vertical()
            .id_salt("rustwa_chat_list_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                if indices.is_empty() {
                    ui.add_space(56.0);
                    ui.vertical_centered(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(54.0, 54.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 27.0, p.chip_bg);
                        draw_icon(ui.painter(), Icon::Chats, r.center(), 26.0, p.faint, 1.7);
                        ui.add_space(10.0);
                        ui.label(RichText::new(empty_title).font(bold(16.0)).color(p.heading));
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(empty_detail)
                                .font(regular(13.0))
                                .color(p.muted),
                        );
                    });
                }
                for index in indices {
                    let chat = &self.chats[index];
                    let is_selected = selected.as_deref() == Some(chat.id.as_str());
                    let is_typing = typing.as_deref() == Some(chat.id.as_str())
                        || typing_chats
                            .get(&chat.id)
                            .is_some_and(|until| *until > Instant::now());
                    let avatar = self.avatars.get(&chat.id);
                    let blocked = self.is_chat_blocked(&chat.id);
                    let (clicked, action) = chat_row(
                        ui,
                        chat,
                        avatar,
                        is_selected,
                        is_typing,
                        blocked,
                        now,
                        p,
                        self.lang,
                    );
                    if clicked {
                        open_id = Some(chat.id.clone());
                    }
                    if let Some(action) = action {
                        row_action = Some((index, action));
                    }
                }
                ui.add_space(6.0);
            });

        if open_new {
            self.new_chat_open = true;
            self.new_chat_error = None;
        }
        if open_group {
            self.group_dialog_open = true;
            self.new_group_error = None;
            self.new_chat_open = false;
        }
        if toggle_theme {
            self.toggle_theme();
        }
        if let Some((index, action)) = row_action {
            if let Some(chat) = self.chats.get(index).cloned() {
                match action {
                    RowAction::Pin => self.toggle_pin(&chat.id),
                    RowAction::Archive => self.toggle_archive(&chat.id),
                    RowAction::MarkRead => self.set_read(&chat.id, 0),
                    RowAction::MarkUnread => self.set_read(&chat.id, 1),
                    RowAction::ToggleBlock => self.toggle_block_chat(&chat.id),
                    RowAction::Lock => self.toggle_lock_chat(&chat.id),
                }
            }
        }
        if let Some(id) = open_id {
            self.open_chat(&id);
        }
    }

    // ----- central area ---------------------------------------------------------

    fn render_central(&mut self, ui: &mut Ui, p: &Palette) {
        if self.onboard_step == OnboardStep::Linking
            && self.connection != ConnectionState::Connected
        {
            self.render_linking_panel(ui, p);
            return;
        }
        if self.nav == NavTab::Status {
            ui.vertical_centered(|ui| {
                ui.add_space(80.0);
                let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 32.0, p.accent_soft);
                draw_icon(ui.painter(), Icon::Clock, r.center(), 30.0, p.accent, 2.0);
                ui.add_space(14.0);
                ui.label(RichText::new("Status").font(bold(24.0)).color(p.heading));
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Select a contact on the left to view their updates.")
                        .font(regular(14.0))
                        .color(p.muted),
                );
            });
            return;
        }
        let Some(chat) = self.selected_chat().cloned() else {
            self.render_empty_state(ui, p);
            return;
        };
        self.render_chat_view(ui, &chat, p);
    }

    fn render_linking_panel(&mut self, ui: &mut Ui, p: &Palette) {
        let mut retry = false;
        let mut cancel = false;
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(p.bg))
            .show(ui, |ui| {
                let area = ui.max_rect();
                let painter = ui.painter().with_clip_rect(area);
                painter.circle_filled(Pos2::new(area.right() - 40.0, area.top() + 30.0), 170.0, alpha(p.accent, 22));
                painter.circle_filled(Pos2::new(area.left() + 20.0, area.bottom() - 30.0), 150.0, alpha(c(0x1FA2A6), 22));

                ui.vertical_centered(|ui| {
                    ui.add_space(((ui.available_height() - 560.0) * 0.35).clamp(12.0, 70.0));
                    Frame::new()
                        .fill(p.panel)
                        .corner_radius(24)
                        .inner_margin(Margin::same(28))
                        .shadow(egui::epaint::Shadow { offset: [0, 10], blur: 36, spread: 0, color: p.shadow })
                        .show(ui, |ui| {
                            ui.set_width(408.0);
                            match self.connection {
                                ConnectionState::Failed | ConnectionState::Disconnected => {
                                    let (r, _) = ui.allocate_exact_size(vec2(58.0, 58.0), Sense::hover());
                                    ui.painter().circle_filled(r.center(), 29.0, alpha(p.danger, 26));
                                    draw_icon(ui.painter(), Icon::Exclamation, r.center(), 30.0, p.danger, 2.0);
                                    ui.add_space(12.0);
                                    ui.label(RichText::new("Could not connect").font(bold(22.0)).color(p.heading));
                                    ui.add_space(4.0);
                                    ui.add(
                                        Label::new(
                                            RichText::new(if self.connection_detail.is_empty() {
                                                "The connection closed before pairing finished.".to_string()
                                            } else {
                                                self.connection_detail.clone()
                                            })
                                            .font(regular(14.0))
                                            .color(p.muted),
                                        )
                                        .wrap(),
                                    );
                                    ui.add_space(18.0);
                                    ui.horizontal(|ui| {
                                        if pill_button(ui, "Try again", true, false, p, 170.0) {
                                            retry = true;
                                        }
                                        if pill_button(ui, "Back", false, false, p, 120.0) {
                                            cancel = true;
                                        }
                                    });
                                }
                                _ => {
                                    let qr_valid = self.qr.as_ref().is_some_and(|qr| Instant::now() < qr.expires_at);
                                    if let Some(qr) = &self.qr {
                                        ui.label(RichText::new("Scan to link RustWA").font(bold(22.0)).color(p.heading));
                                        ui.add_space(4.0);
                                        ui.add(
                                            Label::new(
                                                RichText::new("Open WhatsApp on your phone, go to Linked devices, then scan this code.")
                                                    .font(regular(13.5))
                                                    .color(p.muted),
                                            )
                                            .wrap(),
                                        );
                                        ui.add_space(16.0);
                                        let (qr_rect, _) = ui.allocate_exact_size(vec2(300.0, 300.0), Sense::hover());
                                        ui.painter().rect_filled(qr_rect.expand(4.0), CornerRadius::same(22), alpha(Color32::BLACK, if p.dark { 50 } else { 18 }));
                                        if qr_valid && draw_qr_code(ui.painter(), &qr.code, qr_rect) {
                                            // QR drawn.
                                        } else {
                                            ui.painter().rect_filled(qr_rect, CornerRadius::same(20), Color32::WHITE);
                                            ui.painter().rect_filled(qr_rect.shrink(2.0), CornerRadius::same(18), Color32::WHITE);
                                            let center = qr_rect.center();
                                            let spinner_rect = Rect::from_center_size(center + vec2(0.0, -8.0), vec2(30.0, 30.0));
                                            ui.put(spinner_rect, Spinner::new().size(28.0).color(p.accent));
                                            ui.painter().text(
                                                center + vec2(0.0, 28.0),
                                                Align2::CENTER_CENTER,
                                                "Refreshing QR code…",
                                                bold(14.0),
                                                c(0x54656F),
                                            );
                                        }
                                        ui.add_space(14.0);
                                        let (remaining, fraction) = if qr_valid {
                                            let rem = qr.expires_at.saturating_duration_since(Instant::now()).as_secs();
                                            (rem, (rem as f32 / qr.total_secs.max(1) as f32).clamp(0.0, 1.0))
                                        } else {
                                            (0, 0.0)
                                        };
                                        let (bar_rect, _) = ui.allocate_exact_size(vec2(300.0, 5.0), Sense::hover());
                                        ui.painter().rect_filled(bar_rect, CornerRadius::same(3), p.chip_bg);
                                        if fraction > 0.0 {
                                            let fill = Rect::from_min_size(bar_rect.min, vec2(bar_rect.width() * fraction, bar_rect.height()));
                                            ui.painter().rect_filled(fill, CornerRadius::same(3), p.accent);
                                        }
                                        ui.add_space(8.0);
                                        ui.horizontal(|ui| {
                                            let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                                            draw_icon(ui.painter(), Icon::Lock, r.center(), 14.0, p.accent, 1.6);
                                            let text = if qr_valid {
                                                format!("Waiting for scan · new code in {remaining}s")
                                            } else {
                                                "Waiting for a fresh QR code…".to_string()
                                            };
                                            ui.label(RichText::new(text).font(bold(13.0)).color(p.muted));
                                        });
                                    } else {
                                        let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                                        ui.painter().circle_filled(r.center(), 32.0, p.accent_soft);
                                        draw_brand_logo(ui.painter(), r.center(), 38.0, p.accent);
                                        ui.add_space(16.0);
                                        ui.label(RichText::new("Connecting to WhatsApp").font(bold(22.0)).color(p.heading));
                                        ui.add_space(6.0);
                                        ui.add(
                                            Label::new(
                                                RichText::new(if self.connection_detail.is_empty() {
                                                    "Setting up a secure session…".to_string()
                                                } else {
                                                    self.connection_detail.clone()
                                                })
                                                .font(regular(14.0))
                                                .color(p.muted),
                                            )
                                            .wrap(),
                                        );
                                        ui.add_space(18.0);
                                        ui.horizontal(|ui| {
                                            ui.add(Spinner::new().size(18.0).color(p.accent));
                                            ui.label(RichText::new("Please wait, this can take a few seconds.").font(regular(13.0)).color(p.muted));
                                        });
                                    }
                                    ui.add_space(18.0);
                                    if pill_button(ui, "Cancel", false, false, p, 140.0) {
                                        cancel = true;
                                    }
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new("RustWA is an unofficial client. Use it at your own risk.")
                                            .font(regular(11.5))
                                            .color(p.faint),
                                    );
                                }
                            }
                        });
                });
            });
        if retry {
            self.retry_linking();
        }
        if cancel {
            self.go_welcome();
        }
    }

    fn render_empty_state(&mut self, ui: &mut Ui, p: &Palette) {
        let mut new_chat = false;
        let mut reconnect = false;
        let mut back = false;
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(p.bg))
            .show(ui, |ui| {
                let area = ui.max_rect();
                let painter = ui.painter().with_clip_rect(area);
                painter.circle_filled(Pos2::new(area.right() - 50.0, area.top() + 50.0), 180.0, alpha(p.accent, 18));
                painter.circle_filled(Pos2::new(area.left() + 50.0, area.bottom() - 40.0), 160.0, alpha(c(0x1FA2A6), 18));

                ui.vertical_centered(|ui| {
                    ui.add_space(((ui.available_height() - 430.0) * 0.38).clamp(20.0, 110.0));
                    let (r, _) = ui.allocate_exact_size(vec2(92.0, 92.0), Sense::hover());
                    draw_brand_logo(ui.painter(), r.center(), 84.0, p.accent);
                    ui.add_space(20.0);

                    match self.mode {
                        Mode::Demo => {
                            ui.label(RichText::new("RustWA for Desktop").font(bold(25.0)).color(p.heading));
                            ui.add_space(6.0);
                            ui.add(
                                Label::new(
                                    RichText::new("Select a chat to start messaging. This demo keeps all conversations on this computer and simulates replies.")
                                        .font(regular(14.5))
                                        .color(p.muted),
                                )
                                .wrap(),
                            );
                            ui.add_space(18.0);
                            if pill_button(ui, "Start a new chat", true, false, p, 190.0) {
                                new_chat = true;
                            }
                            ui.add_space(6.0);
                            ui.label(RichText::new("Messages are end-to-end encrypted in linked mode.").font(regular(12.5)).color(p.faint));
                        }
                        Mode::Live => match self.connection {
                            ConnectionState::Connected => {
                                ui.label(RichText::new("You are connected").font(bold(25.0)).color(p.heading));
                                ui.add_space(6.0);
                                ui.add(
                                    Label::new(
                                        RichText::new("No chat is selected. Pick a conversation on the left, or start a new one with a phone number.")
                                            .font(regular(14.5))
                                            .color(p.muted),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(18.0);
                                if pill_button(ui, "Start a new chat", true, false, p, 190.0) {
                                    new_chat = true;
                                }
                            }
                            ConnectionState::Disconnected | ConnectionState::Failed => {
                                let (ex_rect, _) = ui.allocate_exact_size(vec2(42.0, 42.0), Sense::hover());
                                ui.painter().circle_filled(ex_rect.center(), 21.0, alpha(p.danger, 28));
                                draw_icon(ui.painter(), Icon::Exclamation, ex_rect.center(), 22.0, p.danger, 2.0);
                                ui.add_space(10.0);
                                ui.label(RichText::new("WhatsApp is not connected").font(bold(23.0)).color(p.heading));
                                ui.add_space(6.0);
                                ui.add(
                                    Label::new(
                                        RichText::new(if self.connection_detail.is_empty() {
                                            "The session ended. Reconnect to send and receive messages.".to_string()
                                        } else {
                                            self.connection_detail.clone()
                                        })
                                        .font(regular(14.0))
                                        .color(p.muted),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(16.0);
                                if pill_button(ui, "Reconnect", true, false, p, 190.0) {
                                    reconnect = true;
                                }
                                ui.add_space(6.0);
                                if pill_button(ui, "Back to welcome", false, false, p, 190.0) {
                                    back = true;
                                }
                            }
                            _ => {
                                ui.add(Spinner::new().size(30.0).color(p.accent));
                                ui.add_space(12.0);
                                ui.label(RichText::new("Connecting to WhatsApp…").font(bold(22.0)).color(p.heading));
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(if self.connection_detail.is_empty() {
                                        "Setting up a secure session."
                                    } else {
                                        self.connection_detail.as_str()
                                    })
                                    .font(regular(14.0))
                                    .color(p.muted),
                                );
                            }
                        },
                        Mode::Onboarding => {}
                    }
                });

                // A few quiet facts along the bottom of the main area.
                if self.mode == Mode::Demo || self.connection == ConnectionState::Connected {
                    let bar = Rect::from_center_size(
                        Pos2::new(area.center().x, area.bottom() - 46.0),
                        vec2((area.width() - 80.0).clamp(320.0, 560.0), 54.0),
                    );
                    let painter = ui.painter();
                    let items = [
                        (Icon::Lock, "End-to-end encrypted", "in linked mode"),
                        (Icon::Chats, "Local history", "stored on this device"),
                        (Icon::Send, "Native Rust", "fast and lightweight"),
                    ];
                    let col_w = bar.width() / items.len() as f32;
                    for (i, (icon, title, detail)) in items.iter().enumerate() {
                        let center = Pos2::new(bar.left() + col_w * (i as f32 + 0.5), bar.center().y);
                        draw_icon(painter, *icon, center + vec2(-col_w * 0.28, -6.0), 18.0, p.accent, 1.7);
                        painter.text(center + vec2(-col_w * 0.28 + 16.0, -6.0), Align2::LEFT_CENTER, *title, bold(12.5), p.heading);
                        painter.text(center + vec2(-col_w * 0.28 + 16.0, 10.0), Align2::LEFT_CENTER, *detail, regular(11.0), p.faint);
                    }
                }
            });

        if new_chat {
            self.new_chat_open = true;
            self.new_chat_error = None;
        }
        if reconnect {
            self.start_backend(true);
        }
        if back {
            self.go_welcome();
        }
    }

    // ----- chat view ------------------------------------------------------------

    fn render_chat_view(&mut self, ui: &mut Ui, chat: &Chat, p: &Palette) {
        // Detect a pasted image and open a preview dialog instead of sending instantly.
        if self.paste_preview.is_none() {
            let ctrl_v = ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::V));
            if ctrl_v {
                if let Some(path) = crate::app::clipboard_image_path() {
                    self.paste_preview = Some(PastePreview {
                        path,
                        texture: None,
                        caption: String::new(),
                    });
                }
            }
        }
        let mut toggle_search = false;
        let mut toggle_pin = false;

        Panel::top("rustwa_chat_header")
            .exact_size(68.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(p.header))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    let (avatar_rect, avatar_resp) =
                        ui.allocate_exact_size(vec2(44.0, 44.0), Sense::click());
                    if let Some(texture) = self.avatars.get(&chat.id) {
                        draw_avatar_image(ui.painter(), avatar_rect.center(), 21.0, texture, None);
                    } else {
                        draw_avatar(
                            ui.painter(),
                            avatar_rect.center(),
                            21.0,
                            &chat.name,
                            chat.color,
                            None,
                        );
                    }
                    if avatar_resp.clicked() {
                        self.profile_open = Some(chat.id.clone());
                    }
                    avatar_resp.on_hover_text("View profile");
                    ui.add_space(3.0);
                    ui.vertical(|ui| {
                        ui.add_space(11.0);
                        let name = if chat.name.is_empty() {
                            name_from_jid(&chat.id)
                        } else {
                            chat.name.clone()
                        };
                        ui.label(RichText::new(name).font(bold(16.5)).color(p.heading));
                        let is_typing = self.typing_chat.as_deref() == Some(chat.id.as_str())
                            || self
                                .typing_chats
                                .get(&chat.id)
                                .is_some_and(|until| *until > Instant::now());
                        let is_blocked = self.is_chat_blocked(&chat.id);
                        let subtitle = if is_blocked {
                            self.tr("blocked").to_string()
                        } else if is_typing {
                            self.tr("typing").to_string()
                        } else {
                            match self.mode {
                                Mode::Demo => self.tr("subtitle_demo").to_string(),
                                Mode::Live => {
                                    if self.connection != ConnectionState::Connected {
                                        self.tf(
                                            "subtitle_not_connected",
                                            &[("status", self.connection.label())],
                                        )
                                    } else if chat.is_group {
                                        self.tr("subtitle_group").to_string()
                                    } else if self.presence.get(&chat.id).copied().unwrap_or(false)
                                    {
                                        self.tr("subtitle_online").to_string()
                                    } else {
                                        self.tr("subtitle_e2e").to_string()
                                    }
                                }
                                Mode::Onboarding => String::new(),
                            }
                        };
                        let subtitle_color = if is_blocked {
                            p.danger
                        } else if is_typing {
                            p.accent
                        } else {
                            p.muted
                        };
                        ui.label(
                            RichText::new(subtitle)
                                .font(regular(12.0))
                                .color(subtitle_color),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(10.0);
                        if icon_button(ui, Icon::VideoCall, 36.0, false, p, self.tr("video_call")) {
                            if let Some(backend) = &self.backend {
                                backend.send(crate::model::BackendCommand::StartCall {
                                    chat_jid: chat.id.clone(),
                                    video: true,
                                });
                            }
                        }
                        if icon_button(ui, Icon::Phone, 36.0, false, p, self.tr("call")) {
                            if let Some(backend) = &self.backend {
                                backend.send(crate::model::BackendCommand::StartCall {
                                    chat_jid: chat.id.clone(),
                                    video: false,
                                });
                            }
                        }
                        if icon_button(
                            ui,
                            Icon::Search,
                            36.0,
                            self.chat_search_open,
                            p,
                            self.tr("search_chat"),
                        ) {
                            toggle_search = true;
                        }
                        if icon_button(
                            ui,
                            Icon::Pin,
                            36.0,
                            chat.pinned,
                            p,
                            if chat.pinned {
                                self.tr("unpin_chat")
                            } else {
                                self.tr("pin_chat")
                            },
                        ) {
                            toggle_pin = true;
                        }
                    });
                });
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(rect.left(), rect.bottom()),
                        Pos2::new(rect.right(), rect.bottom()),
                    ],
                    Stroke::new(1.0, p.border),
                );
            });

        if self.pinned.contains_key(&chat.id) {
            let preview = self
                .pinned_text_for(&chat.id)
                .filter(|text| !text.trim().is_empty())
                .unwrap_or_else(|| self.tr("pinned_banner").to_string());
            Panel::top("rustwa_pinned_banner")
                .resizable(false)
                .show_separator_line(false)
                .frame(
                    Frame::NONE
                        .fill(p.panel)
                        .inner_margin(Margin::symmetric(14, 7)),
                )
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                        draw_icon(ui.painter(), Icon::Pin, r.center(), 14.0, p.accent, 1.6);
                        ui.label(
                            RichText::new(self.tr("pinned_banner"))
                                .font(bold(12.0))
                                .color(p.accent),
                        );
                        ui.label(RichText::new(preview).font(regular(12.5)).color(p.muted));
                    });
                });
        }

        if self.chat_search_open {
            Panel::top("rustwa_chat_search")
                .resizable(false)
                .show_separator_line(false)
                .frame(
                    Frame::NONE
                        .fill(p.panel)
                        .inner_margin(Margin::symmetric(14, 8)),
                )
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        Frame::new()
                            .fill(p.input_bg)
                            .corner_radius(18)
                            .inner_margin(Margin::symmetric(12, 6))
                            .show(ui, |ui| {
                                ui.set_width((ui.available_width() - 96.0).max(120.0));
                                ui.horizontal(|ui| {
                                    let (r, _) =
                                        ui.allocate_exact_size(vec2(17.0, 17.0), Sense::hover());
                                    draw_icon(
                                        ui.painter(),
                                        Icon::Search,
                                        r.center(),
                                        15.0,
                                        p.muted,
                                        1.6,
                                    );
                                    ui.add(
                                        TextEdit::singleline(&mut self.chat_search)
                                            .frame(Frame::NONE)
                                            .font(regular(14.0))
                                            .text_color(p.heading)
                                            .hint_text("Search messages")
                                            .desired_width(ui.available_width()),
                                    );
                                });
                            });
                        let query = self.chat_search.trim().to_lowercase();
                        if !query.is_empty() {
                            let count = self
                                .messages
                                .get(&chat.id)
                                .map(|msgs| {
                                    msgs.iter()
                                        .filter(|m| m.text.to_lowercase().contains(&query))
                                        .count()
                                })
                                .unwrap_or(0);
                            let label = if count == 1 {
                                "1 match".to_string()
                            } else {
                                format!("{count} matches")
                            };
                            ui.label(RichText::new(label).font(regular(12.0)).color(p.muted));
                        }
                        if icon_button(ui, Icon::Close, 30.0, false, p, "Close search") {
                            self.chat_search_open = false;
                            self.chat_search.clear();
                        }
                    });
                });
        }

        self.render_composer(ui, p);

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(p.chat_bg))
            .show(ui, |ui| {
                self.render_messages(ui, chat, p);
            });

        if toggle_search {
            self.chat_search_open = !self.chat_search_open;
            if !self.chat_search_open {
                self.chat_search.clear();
            }
        }
        if toggle_pin {
            self.toggle_pin(&chat.id);
        }
    }

    fn render_status_list(&mut self, ui: &mut Ui, p: &Palette) {
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("Status").font(bold(23.0)).color(p.heading));
                ui.label(
                    RichText::new("Recent updates from your contacts")
                        .font(regular(12.5))
                        .color(p.muted),
                );
            });
        });
        ui.add_space(8.0);
        let now = now_secs();
        let fresh: Vec<StatusItem> = self
            .statuses
            .iter()
            .filter(|item| now - item.timestamp <= 86_400)
            .cloned()
            .collect();
        let mut authors: Vec<String> = Vec::new();
        for item in &fresh {
            if !authors.contains(&item.sender_id) {
                authors.push(item.sender_id.clone());
            }
        }
        authors.sort_by(|a, b| {
            let la = fresh
                .iter()
                .filter(|i| i.sender_id == *a)
                .map(|i| i.timestamp)
                .max()
                .unwrap_or(0);
            let lb = fresh
                .iter()
                .filter(|i| i.sender_id == *b)
                .map(|i| i.timestamp)
                .max()
                .unwrap_or(0);
            lb.cmp(&la)
        });

        ScrollArea::vertical()
            .id_salt("rustwa_status_list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                if authors.is_empty() {
                    ui.add_space(56.0);
                    ui.vertical_centered(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(54.0, 54.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 27.0, p.chip_bg);
                        draw_icon(ui.painter(), Icon::Clock, r.center(), 26.0, p.faint, 1.7);
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("No recent status updates")
                                .font(bold(16.0))
                                .color(p.heading),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new("New status updates from contacts appear here.")
                                .font(regular(13.0))
                                .color(p.muted),
                        );
                    });
                    return;
                }
                for author in authors {
                    let items: Vec<StatusItem> = fresh
                        .iter()
                        .filter(|item| item.sender_id == author)
                        .cloned()
                        .collect();
                    if items.is_empty() {
                        continue;
                    }
                    let latest = items.iter().map(|i| i.timestamp).max().unwrap_or(0);
                    let count = items.len();
                    let name = if let Some(first) = items.first() {
                        if let Some(contact) = self.contact_name_for(&author) {
                            contact.to_string()
                        } else {
                            first.sender_name.clone()
                        }
                    } else {
                        name_from_jid(&author)
                    };
                    let preview = items
                        .last()
                        .map(|item| {
                            if !item.text.trim().is_empty() {
                                item.text.trim().to_string()
                            } else if matches!(item.kind, MediaKind::Image | MediaKind::Sticker) {
                                "Photo".to_string()
                            } else if item.kind == MediaKind::Video {
                                "Video".to_string()
                            } else {
                                "Status".to_string()
                            }
                        })
                        .unwrap_or_default();
                    let avatar = self.avatars.get(&author);
                    let width = ui.available_width();
                    let (rect, resp) = ui.allocate_exact_size(vec2(width, 74.0), Sense::click());
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                    if resp.hovered() {
                        ui.painter().rect_filled(rect, 0.0, p.hover);
                    }
                    let avatar_center = Pos2::new(rect.left() + 38.0, rect.center().y);
                    if let Some(texture) = avatar {
                        draw_avatar_image(ui.painter(), avatar_center, 24.0, texture, None);
                    } else {
                        draw_avatar(
                            ui.painter(),
                            avatar_center,
                            24.0,
                            &name,
                            color_for_id(&author),
                            None,
                        );
                    }
                    let text_left = rect.left() + 76.0;
                    ui.painter().text(
                        Pos2::new(text_left, rect.top() + 20.0),
                        Align2::LEFT_TOP,
                        name,
                        bold(15.0),
                        p.heading,
                    );
                    ui.painter().text(
                        Pos2::new(text_left, rect.top() + 40.0),
                        Align2::LEFT_TOP,
                        preview,
                        regular(13.0),
                        p.muted,
                    );
                    let time_text = list_time(latest, now);
                    let time_galley =
                        ui.painter()
                            .layout_no_wrap(time_text, regular(12.0), p.muted);
                    ui.painter().galley(
                        Pos2::new(
                            rect.right() - 14.0 - time_galley.size().x,
                            rect.top() + 20.0,
                        ),
                        time_galley,
                        p.muted,
                    );
                    if count > 1 {
                        ui.painter().text(
                            Pos2::new(rect.right() - 14.0, rect.top() + 40.0),
                            Align2::RIGHT_TOP,
                            format!("{count} updates"),
                            regular(11.5),
                            p.accent,
                        );
                    }
                    if resp.clicked() {
                        self.status_viewer = Some(StatusViewer {
                            sender_id: author.clone(),
                            index: 0,
                            started: Instant::now(),
                        });
                        self.request_status_download(&items[0].wa_id);
                    }
                }
                ui.add_space(6.0);
            });
    }

    fn render_messages(&mut self, ui: &mut Ui, chat: &Chat, p: &Palette) {
        let stick = self.scroll_to_bottom;
        self.scroll_to_bottom = false;

        let area = ui.max_rect();
        paint_soft_pattern(ui.painter(), area, p.doodle);

        let query = if self.chat_search_open {
            self.chat_search.trim().to_lowercase()
        } else {
            String::new()
        };
        let now = now_secs();
        let typing = self.typing_chat.as_deref() == Some(chat.id.as_str())
            || self
                .typing_chats
                .get(&chat.id)
                .is_some_and(|until| *until > Instant::now());
        let demo = self.mode == Mode::Demo;
        let msgs = self.messages.remove(&chat.id).unwrap_or_default();
        let filtered_total = if query.is_empty() {
            msgs.len()
        } else {
            msgs.iter()
                .filter(|m| m.text.to_lowercase().contains(&query))
                .count()
        };
        let mut copied: Option<String> = None;
        let mut bubble_actions: Vec<BubbleAction> = Vec::new();
        let http_copy = ui.ctx().clone();

        // Encryption / demo notice, pinned above the scrolling messages.
        let notice_bg = if p.dark { c(0x182229) } else { c(0xFFF3C4) };
        let notice_fg = if p.dark { p.muted } else { c(0x54656F) };
        let notice_text = if demo {
            self.tr("demo_pill")
        } else {
            self.tr("e2e_pill")
        };
        ui.add_space(8.0);
        centered_pill(
            ui,
            notice_text,
            Some(Icon::Lock),
            notice_bg,
            notice_fg,
            regular(12.0),
            28.0,
            None,
        );
        ui.add_space(6.0);

        ScrollArea::vertical()
            .id_salt("rustwa_messages_scroll")
            .auto_shrink([false, false])
            .stick_to_bottom(stick)
            .show(ui, |ui| {
                let content_w = ui.available_width();
                let side = 22.0_f32.min(content_w * 0.05);
                ui.add_space(6.0);

                if filtered_total == 0 && !typing {
                    ui.add_space(72.0);
                    ui.vertical_centered(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(58.0, 58.0), Sense::hover());
                        ui.painter()
                            .circle_filled(r.center(), 29.0, alpha(p.accent, 26));
                        draw_icon(ui.painter(), Icon::Chats, r.center(), 28.0, p.accent, 1.8);
                        ui.add_space(10.0);
                        if !query.is_empty() {
                            ui.label(
                                RichText::new(self.tr("no_match"))
                                    .font(bold(16.0))
                                    .color(p.heading),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(self.tr("no_match_detail"))
                                    .font(regular(13.0))
                                    .color(p.muted),
                            );
                        } else {
                            ui.label(
                                RichText::new(self.tr("start_conv"))
                                    .font(bold(16.0))
                                    .color(p.heading),
                            );
                            ui.add_space(2.0);
                            let detail = if demo {
                                self.tr("start_demo_detail")
                            } else if chat.is_group {
                                self.tr("start_group_detail")
                            } else {
                                self.tr("start_dm_detail")
                            };
                            ui.label(RichText::new(detail).font(regular(13.0)).color(p.muted));
                        }
                    });
                    ui.add_space(30.0);
                }

                let mut last_day: Option<chrono::NaiveDate> = None;
                let mut index = 0usize;
                while index < msgs.len() {
                    let msg = &msgs[index];
                    if !query.is_empty() && !msg.text.to_lowercase().contains(&query) {
                        index += 1;
                        continue;
                    }
                    let day = Local
                        .timestamp_opt(msg.timestamp, 0)
                        .single()
                        .map(|dt| dt.date_naive());
                    if day != last_day && day.is_some() {
                        last_day = day;
                        ui.add_space(4.0);
                        centered_pill(
                            ui,
                            &format_day_separator(msg.timestamp, now),
                            None,
                            p.panel,
                            p.muted,
                            regular(11.5),
                            26.0,
                            Some(p.shadow),
                        );
                        ui.add_space(8.0);
                    }
                    // Group consecutive photos from the same sender into an album.
                    let mut group_end = index + 1;
                    if query.is_empty() && msg.kind == MediaKind::Image && !msg.deleted {
                        while group_end < msgs.len() {
                            let next = &msgs[group_end];
                            let prev = &msgs[group_end - 1];
                            if next.kind == MediaKind::Image
                                && !next.deleted
                                && next.from_me == msg.from_me
                                && next.sender_id == msg.sender_id
                                && (next.timestamp - prev.timestamp).abs() <= 15
                                && (next.timestamp - msg.timestamp).abs() <= 90
                            {
                                group_end += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    if group_end - index > 1 {
                        let group = &msgs[index..group_end];
                        let items: Vec<(String, Option<TextureHandle>)> = group
                            .iter()
                            .map(|m| {
                                let key = if !m.wa_id.is_empty() {
                                    m.wa_id.clone()
                                } else {
                                    m.id.clone()
                                };
                                let tex = self.active_sticker_texture(&key);
                                (key, tex)
                            })
                            .collect();
                        let actions = album_bubble(
                            ui,
                            group,
                            &items,
                            side,
                            chat.is_group && !group[0].from_me,
                            p,
                        );
                        bubble_actions.extend(actions);
                        index = group_end;
                        continue;
                    }
                    let show_sender = chat.is_group && !msg.from_me;
                    let key_owned = if !msg.wa_id.is_empty() {
                        msg.wa_id.clone()
                    } else {
                        msg.id.clone()
                    };
                    let key = key_owned.as_str();
                    let texture = self.active_sticker_texture(key);
                    let reply_sender = if msg.reply_to_id.is_empty() && msg.reply_to_text.is_empty()
                    {
                        String::new()
                    } else {
                        let raw = msg.reply_to_sender.trim();
                        if raw.is_empty()
                            || raw == "me"
                            || self
                                .self_jid
                                .as_deref()
                                .is_some_and(|own| same_user(own, raw))
                        {
                            "You".to_string()
                        } else if let Some(name) = self.contact_name_for(raw) {
                            name.to_string()
                        } else {
                            name_from_jid(raw)
                        }
                    };
                    let audio_key = format!("{key}:audio");
                    let playing = (msg.kind == MediaKind::Voice
                        && self.playing_voice.as_deref() == Some(key))
                        || (msg.kind == MediaKind::Sticker
                            && self.playing_voice.as_deref() == Some(audio_key.as_str()));
                    let audio_progress = if playing {
                        let lookup_key = if msg.kind == MediaKind::Voice {
                            key
                        } else {
                            audio_key.as_str()
                        };
                        self.audio.progress(lookup_key).map(|(pos, total)| {
                            (
                                pos.as_secs_f32() / total.as_secs_f32().max(0.001),
                                pos.as_secs(),
                                total.as_secs(),
                            )
                        })
                    } else {
                        None
                    };
                    let is_pinned = self
                        .pinned
                        .get(&chat.id)
                        .is_some_and(|pinned| pinned == key || pinned == &msg.id);
                    if let Some(action) = message_bubble(
                        ui,
                        msg,
                        side,
                        show_sender,
                        p,
                        texture.as_ref(),
                        &reply_sender,
                        playing,
                        audio_progress,
                        self.lang,
                        is_pinned,
                    ) {
                        bubble_actions.push(action);
                    }
                    index += 1;
                }
                let has_visible_animation = msgs.iter().any(|msg| {
                    let key = if msg.wa_id.is_empty() {
                        msg.id.clone()
                    } else {
                        msg.wa_id.clone()
                    };
                    self.animated_stickers.contains_key(&key)
                });
                if has_visible_animation {
                    ui.ctx().request_repaint_after(Duration::from_millis(80));
                }

                if typing {
                    typing_bubble(ui, chat, side, p);
                }
                ui.add_space(12.0);
                if stick {
                    ui.scroll_to_cursor(Some(Align::BOTTOM));
                }
            });
        self.messages.insert(chat.id.clone(), msgs);

        for action in bubble_actions {
            match action {
                BubbleAction::Copy(text) => {
                    http_copy.copy_text(text.clone());
                    copied = Some(text);
                }
                BubbleAction::PlayVoice(wa_id) => {
                    self.request_media_download(&chat.id, &wa_id);
                }
                BubbleAction::Download(wa_id) => {
                    self.request_media_download(&chat.id, &wa_id);
                    self.show_toast("Downloading media…".to_string(), false);
                }
                BubbleAction::OpenFile(wa_id) => {
                    self.request_media_download(&chat.id, &wa_id);
                }
                BubbleAction::PlayStickerAudio(key) => {
                    self.play_sticker_audio(&key);
                }
                BubbleAction::React(key, emoji) => {
                    self.send_reaction(&key, &emoji);
                }
                BubbleAction::Edit(key) => {
                    self.editing_message = Some(key.clone());
                    if let Some(msg) = self.messages.get(&chat.id).and_then(|list| {
                        list.iter()
                            .find(|m| (!m.wa_id.is_empty() && m.wa_id == key) || m.id == key)
                    }) {
                        self.draft = msg.text.clone();
                    }
                    self.composer_focus = true;
                    self.reply_target = None;
                }
                BubbleAction::Reply(key) => {
                    if let Some(msg) = self
                        .messages
                        .get(&chat.id)
                        .and_then(|list| {
                            list.iter()
                                .find(|m| (!m.wa_id.is_empty() && m.wa_id == key) || m.id == key)
                        })
                        .cloned()
                    {
                        let sender_name = if msg.from_me {
                            "You".to_string()
                        } else if let Some(name) = self.contact_name_for(&msg.sender_id) {
                            name.to_string()
                        } else {
                            msg.sender_name.clone()
                        };
                        let sender_id = if msg.from_me {
                            self.self_jid.clone().unwrap_or_else(|| "me".to_string())
                        } else {
                            msg.sender_id.clone()
                        };
                        self.reply_target = Some(ReplyTarget {
                            wa_id: if msg.wa_id.is_empty() {
                                msg.id.clone()
                            } else {
                                msg.wa_id.clone()
                            },
                            sender_id,
                            sender_name,
                            text: msg.text.clone(),
                        });
                        self.composer_focus = true;
                    }
                }
                BubbleAction::DeleteLocal(key) => {
                    self.delete_message_local(&key);
                }
                BubbleAction::DeleteEveryone(key) => {
                    self.delete_message_everyone(&key);
                }
                BubbleAction::SaveMedia(key, kind) => {
                    self.save_media(&key, kind);
                }
                BubbleAction::OpenImage(key) => {
                    self.image_viewer = Some(key);
                }
                BubbleAction::OpenLink(url) => {
                    ui::open_url(&url);
                }
                BubbleAction::PinMessage(key, pin) => {
                    if let Some(msg) = self.messages.get(&chat.id).and_then(|list| {
                        list.iter()
                            .find(|m| (!m.wa_id.is_empty() && m.wa_id == key) || m.id == key)
                            .cloned()
                    }) {
                        self.request_pin_message(&msg, pin);
                    }
                }
                BubbleAction::JoinGroupInvite {
                    group_jid,
                    code,
                    expiration,
                    admin_jid,
                } => {
                    if let Some(backend) = &self.backend {
                        backend.send(crate::model::BackendCommand::JoinGroupInvite {
                            group_jid,
                            code,
                            expiration,
                            admin_jid,
                        });
                        self.show_toast("Joining group…".to_string(), false);
                    }
                }
            }
        }
        if copied.is_some() {
            self.show_toast("Message copied to clipboard".to_string(), false);
        }
    }

    fn render_composer(&mut self, ui: &mut Ui, p: &Palette) {
        let can_send_transport =
            self.mode == Mode::Demo || self.connection == ConnectionState::Connected;
        let mut send_now = false;
        let mut clear_reply = false;

        Panel::bottom("rustwa_composer")
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(p.header).inner_margin(Margin {
                left: 14,
                right: 14,
                top: 10,
                bottom: 12,
            }))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(rect.left() - 14.0, rect.top() - 10.0),
                        Pos2::new(rect.right() + 14.0, rect.top() - 10.0),
                    ],
                    Stroke::new(1.0, p.border),
                );

                let mut send_sticker_hash: Option<String> = None;
                if let Some(reply) = self.reply_target.clone() {
                    ui.horizontal(|ui| {
                        Frame::new()
                            .fill(p.chip_bg)
                            .corner_radius(8)
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.set_width((ui.available_width() - 36.0).max(120.0));
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(self.tf(
                                            "reply_to",
                                            &[("name", &reply.sender_name)],
                                        ))
                                        .font(bold(12.0))
                                        .color(p.accent),
                                    );
                                    let preview: String = reply.text.chars().take(90).collect();
                                    ui.label(
                                        RichText::new(preview).font(regular(12.5)).color(p.muted),
                                    );
                                });
                                if icon_button(ui, Icon::Close, 26.0, false, p, "Cancel reply") {
                                    clear_reply = true;
                                }
                            });
                    });
                    ui.add_space(4.0);
                }
                if let Some(hash) = send_sticker_hash {
                    self.send_sticker(&hash);
                }

                if self.emoji_open {
                    ScrollArea::vertical()
                        .id_salt("rustwa_emoji_picker")
                        .max_height(126.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                                for emoji in EMOJIS {
                                    if emoji_chip(ui, emoji, p) {
                                        self.draft.push_str(emoji);
                                        self.composer_focus = true;
                                    }
                                }
                            });
                        });
                    ui.add_space(4.0);
                }

                if self.editing_message.is_some() {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Editing message")
                                .font(regular(12.0))
                                .color(p.accent),
                        );
                        if ui.small_button("Cancel").clicked() {
                            self.editing_message = None;
                            self.draft.clear();
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if icon_button(ui, Icon::Attach, 38.0, false, p, "Send photos") {
                        if let Some(paths) = rfd::FileDialog::new()
                            .add_filter("Photos", &["jpg", "jpeg", "png", "webp"])
                            .pick_files()
                        {
                            for path in paths {
                                self.send_photo(path, None);
                            }
                        }
                    }
                    if icon_button(ui, Icon::Document, 38.0, false, p, "Send document") {
                        if let Some(path) = rfd::FileDialog::new().pick_file() {
                            self.send_document(path);
                        }
                    }
                    if icon_button(
                        ui,
                        Icon::Sticker,
                        38.0,
                        self.sticker_picker_open,
                        p,
                        "Saved stickers",
                    ) {
                        self.sticker_picker_open = !self.sticker_picker_open;
                        if self.sticker_picker_open {
                            self.emoji_open = false;
                        }
                    }
                    if icon_button(ui, Icon::Emoji, 38.0, self.emoji_open, p, "Emoji") {
                        self.emoji_open = !self.emoji_open;
                        if self.emoji_open {
                            self.sticker_picker_open = false;
                        }
                    }
                    let send_w = 42.0;
                    let avail = ui.available_width();
                    let input_inner_w = (avail - send_w - 10.0 - 32.0 - 114.0).max(80.0);

                    Frame::new()
                        .fill(p.input_bg)
                        .corner_radius(22)
                        .inner_margin(Margin::symmetric(16, 8))
                        .show(ui, |ui| {
                            ui.set_width(input_inner_w);
                            let type_hint = self.tr("type_message");
                            let edit = TextEdit::multiline(&mut self.draft)
                                .frame(Frame::NONE)
                                .font(regular(15.0))
                                .text_color(p.heading)
                                .hint_text(type_hint)
                                .desired_width(f32::INFINITY)
                                .desired_rows(1)
                                .lock_focus(true);
                            let resp = ui.add(edit);
                            if resp.changed() {
                                self.expand_emoji_shortcodes();
                            }
                            if self.composer_focus {
                                resp.request_focus();
                                self.composer_focus = false;
                            }
                        });

                    let typing_now = !self.draft.trim().is_empty()
                        && self.mode == Mode::Live
                        && self.connection == ConnectionState::Connected;
                    if typing_now {
                        let chat_id = self.selected.clone().unwrap_or_default();
                        if self.typing_sent.as_ref() != Some(&(chat_id, true))
                            || self.typing_sent_at.elapsed() > Duration::from_secs(4)
                        {
                            self.typing_sent = None;
                            self.update_typing(true);
                        }
                    } else {
                        self.update_typing(false);
                    }

                    let draft_ready = !self.draft.trim().is_empty() && can_send_transport;
                    if draft_ready
                        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
                    {
                        send_now = true;
                    }

                    let (send_rect, send_resp) =
                        ui.allocate_exact_size(vec2(send_w, send_w), Sense::click());
                    let send_resp = send_resp.on_hover_cursor(CursorIcon::PointingHand);
                    let send_resp = if draft_ready {
                        send_resp                        .on_hover_text(self.tr("send_message"))
                    } else if !can_send_transport {
                        send_resp.on_hover_text(self.tr("connect_to_send"))
                    } else {
                        send_resp.on_hover_text(self.tr("type_first"))
                    };
                    let bg = if draft_ready {
                        if send_resp.hovered() {
                            p.accent_hover
                        } else {
                            p.accent
                        }
                    } else {
                        p.chip_bg
                    };
                    let fg = if draft_ready { p.on_accent } else { p.faint };
                    ui.painter().circle_filled(send_rect.center(), 21.0, bg);
                    draw_icon(
                        ui.painter(),
                        Icon::Send,
                        send_rect.center() + vec2(-1.0, 0.0),
                        20.0,
                        fg,
                        1.8,
                    );
                    if draft_ready && send_resp.clicked() {
                        send_now = true;
                    }
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(44.0);
                    let hint = match self.mode {
                        Mode::Demo => self.tr("enter_hint_demo").to_string(),
                        Mode::Live if self.connection == ConnectionState::Connected => {
                            self.tr("enter_hint").to_string()
                        }
                        Mode::Live => {
                            format!("{} — {}", self.connection.label(), self.tr("connect_to_send"))
                        }
                        Mode::Onboarding => String::new(),
                    };
                    ui.label(RichText::new(hint).font(regular(11.0)).color(p.faint));
                });
            });

        if clear_reply {
            self.reply_target = None;
        }
        if send_now {
            self.send_current();
            self.composer_focus = true;
        }
    }

    pub(crate) fn render_image_viewer(&mut self, ctx: &Context) {
        let Some(key) = self.image_viewer.clone() else {
            return;
        };
        let Some(texture) = self.active_sticker_texture(&key) else {
            self.image_viewer = None;
            return;
        };
        let screen = ctx.content_rect();
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        egui::Area::new(egui::Id::new("rustwa_image_viewer"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_black_alpha(235));
                let tex_size = texture.resolution_vec2();
                let max = rect.size() * 0.92;
                let scale = (max.x / tex_size.x.max(1.0))
                    .min(max.y / tex_size.y.max(1.0))
                    .min(4.0);
                let size = tex_size * scale;
                let img_rect = Rect::from_center_size(rect.center(), size);
                ui.painter().image(
                    texture.id(),
                    img_rect,
                    Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                if resp.clicked() {
                    close = true;
                }
            });
        if close {
            self.image_viewer = None;
        }
        if self.animated_stickers.contains_key(&key) {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    pub(crate) fn render_status_viewer(&mut self, ctx: &Context) {
        let Some(viewer) = self.status_viewer.clone() else {
            return;
        };
        let now = now_secs();
        let items: Vec<StatusItem> = self
            .statuses
            .iter()
            .filter(|item| item.sender_id == viewer.sender_id && now - item.timestamp <= 86_400)
            .cloned()
            .collect();
        if items.is_empty() {
            self.status_viewer = None;
            return;
        }
        let index = viewer.index.min(items.len().saturating_sub(1));
        let item = items[index].clone();
        let elapsed = viewer.started.elapsed().as_secs_f32();
        let duration = match item.kind {
            MediaKind::Image | MediaKind::Sticker => 5.0,
            MediaKind::Video => 8.0,
            _ => 4.0,
        };
        if elapsed >= duration {
            if index + 1 < items.len() {
                self.status_viewer = Some(StatusViewer {
                    sender_id: viewer.sender_id.clone(),
                    index: index + 1,
                    started: Instant::now(),
                });
                self.request_status_download(&items[index + 1].wa_id);
            } else {
                self.status_viewer = None;
            }
            return;
        }
        let progress = (elapsed / duration).clamp(0.0, 1.0);
        let mut close = false;
        let mut next = false;
        let mut prev = false;
        let mut open_video = false;
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::new("rustwa_status_viewer"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_black_alpha(245));
                let top = rect.top() + 18.0;
                let bar_w = (rect.width() - 24.0).max(120.0);
                let bar_left = rect.left() + 12.0;
                let segment_w = (bar_w / items.len().max(1) as f32).max(8.0);
                for (i, _) in items.iter().enumerate() {
                    let x = bar_left + i as f32 * segment_w;
                    let track =
                        Rect::from_min_size(Pos2::new(x + 2.0, top), vec2(segment_w - 4.0, 3.0));
                    ui.painter().rect_filled(
                        track,
                        CornerRadius::same(2),
                        Color32::from_white_alpha(45),
                    );
                    if i < index {
                        ui.painter()
                            .rect_filled(track, CornerRadius::same(2), Color32::WHITE);
                    } else if i == index {
                        let fill = Rect::from_min_size(
                            track.min,
                            vec2(track.width() * progress, track.height()),
                        );
                        ui.painter()
                            .rect_filled(fill, CornerRadius::same(2), Color32::WHITE);
                    }
                }
                let header_y = top + 16.0;
                let name = if let Some(contact) = self.contact_name_for(&item.sender_id) {
                    contact.to_string()
                } else {
                    item.sender_name.clone()
                };
                ui.painter().text(
                    Pos2::new(bar_left, header_y),
                    Align2::LEFT_TOP,
                    name,
                    bold(16.0),
                    Color32::WHITE,
                );
                ui.painter().text(
                    Pos2::new(bar_left, header_y + 22.0),
                    Align2::LEFT_TOP,
                    list_time(item.timestamp, now),
                    regular(12.0),
                    Color32::from_white_alpha(170),
                );
                let close_rect = Rect::from_center_size(
                    Pos2::new(rect.right() - 24.0, header_y + 10.0),
                    vec2(32.0, 32.0),
                );
                ui.painter().circle_filled(
                    close_rect.center(),
                    14.0,
                    Color32::from_white_alpha(35),
                );
                draw_icon(
                    ui.painter(),
                    Icon::Close,
                    close_rect.center(),
                    14.0,
                    Color32::WHITE,
                    1.5,
                );
                if ui
                    .interact(close_rect, ui.id().with("status_close"), Sense::click())
                    .clicked()
                {
                    close = true;
                }

                let content_rect = Rect::from_min_max(
                    Pos2::new(rect.left() + 24.0, rect.top() + 92.0),
                    Pos2::new(rect.right() - 24.0, rect.bottom() - 40.0),
                );
                if matches!(item.kind, MediaKind::Image | MediaKind::Sticker) {
                    let key = item.wa_id.clone();
                    if item.media_path.is_empty() {
                        self.request_status_download(&key);
                        ui.painter().text(
                            content_rect.center(),
                            Align2::CENTER_CENTER,
                            "Loading…",
                            regular(18.0),
                            Color32::from_white_alpha(180),
                        );
                    } else if let Some(texture) = self.active_sticker_texture(&key) {
                        let s = texture.resolution_vec2();
                        if s.x > 0.0 && s.y > 0.0 {
                            let scale = (content_rect.width() / s.x)
                                .min(content_rect.height() / s.y)
                                .min(2.0);
                            let size = s * scale;
                            let img_rect = Rect::from_center_size(content_rect.center(), size);
                            ui.painter().image(
                                texture.id(),
                                img_rect,
                                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                    }
                } else if item.kind == MediaKind::Video {
                    if item.media_path.is_empty() {
                        self.request_status_download(&item.wa_id);
                    } else {
                        open_video = true;
                    }
                    let play_center = content_rect.center();
                    ui.painter()
                        .circle_filled(play_center, 34.0, Color32::from_white_alpha(40));
                    draw_icon(
                        ui.painter(),
                        Icon::Play,
                        play_center,
                        28.0,
                        Color32::WHITE,
                        2.0,
                    );
                    ui.painter().text(
                        Pos2::new(play_center.x, play_center.y + 48.0),
                        Align2::CENTER_TOP,
                        if item.media_path.is_empty() {
                            "Loading video…"
                        } else {
                            "Tap to open video"
                        },
                        regular(13.0),
                        Color32::from_white_alpha(180),
                    );
                } else if !item.text.trim().is_empty() {
                    let galley = ui.painter().layout(
                        item.text.clone(),
                        regular(22.0),
                        Color32::WHITE,
                        content_rect.width().min(420.0),
                    );
                    ui.painter().galley(
                        Pos2::new(
                            content_rect.center().x - galley.size().x * 0.5,
                            content_rect.center().y - galley.size().y * 0.5,
                        ),
                        galley,
                        Color32::WHITE,
                    );
                }
                if resp.clicked() {
                    let x = resp.hover_pos().unwrap_or(rect.center()).x;
                    if x < rect.center().x {
                        prev = true;
                    } else {
                        next = true;
                    }
                }
            });
        if close {
            self.status_viewer = None;
        } else if prev {
            if index > 0 {
                self.status_viewer = Some(StatusViewer {
                    sender_id: viewer.sender_id.clone(),
                    index: index - 1,
                    started: Instant::now(),
                });
                self.request_status_download(&items[index - 1].wa_id);
            }
        } else if next {
            if index + 1 < items.len() {
                self.status_viewer = Some(StatusViewer {
                    sender_id: viewer.sender_id.clone(),
                    index: index + 1,
                    started: Instant::now(),
                });
                self.request_status_download(&items[index + 1].wa_id);
            } else {
                self.status_viewer = None;
            }
        }
        if open_video {
            if let Some(status) = self
                .statuses
                .iter()
                .find(|s| s.wa_id == item.wa_id)
                .cloned()
            {
                let path = self.media_dir().join(&status.media_path);
                ui::open_media_file(&path);
            }
        }
    }
}

// ----- custom painted widgets ---------------------------------------------------

fn filter_chip(ui: &mut Ui, label: &str, active: bool, p: &Palette) -> bool {
    let font = if active { bold(12.5) } else { regular(12.5) };
    let color = if active { p.accent } else { p.muted };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, color);
    let width = galley.size().x + 24.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let bg = if active {
        p.accent_soft
    } else if resp.hovered() {
        p.hover
    } else {
        p.chip_bg
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(14), bg);
    painter.galley(rect.center() - galley.size() * 0.5, galley, color);
    resp.clicked()
}

fn chat_row(
    ui: &mut Ui,
    chat: &Chat,
    avatar: Option<&egui::TextureHandle>,
    selected: bool,
    typing: bool,
    blocked: bool,
    now: i64,
    p: &Palette,
    lang: Lang,
) -> (bool, Option<RowAction>) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 74.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = resp.hovered();
    let painter = ui.painter().with_clip_rect(rect);
    if selected {
        painter.rect_filled(rect, 0.0, p.selected);
    } else if hovered {
        painter.rect_filled(rect, 0.0, p.hover);
    }

    let avatar_center = Pos2::new(rect.left() + 38.0, rect.center().y);
    if let Some(texture) = avatar {
        draw_avatar_image(&painter, avatar_center, 24.0, texture, None);
    } else {
        draw_avatar(&painter, avatar_center, 24.0, &chat.name, chat.color, None);
    }
    if chat.is_group {
        let badge = Pos2::new(avatar_center.x + 17.0, avatar_center.y + 17.0);
        painter.circle_filled(badge, 8.0, p.panel);
        draw_icon(&painter, Icon::Chats, badge, 11.0, p.muted, 1.2);
    }

    let text_left = rect.left() + 76.0;
    let right = rect.right() - 14.0;

    // Time label.
    let time_color = if chat.unread > 0 { p.accent } else { p.muted };
    let time_galley =
        painter.layout_no_wrap(list_time(chat.last_time, now), regular(11.5), time_color);
    let time_w = time_galley.size().x;
    painter.galley(
        Pos2::new(right - time_w, rect.top() + 17.0),
        time_galley,
        time_color,
    );

    // Unread badge.
    let badge_w = if chat.unread > 0 {
        let text = if chat.unread > 99 {
            "99+".to_string()
        } else {
            chat.unread.to_string()
        };
        let galley = painter.layout_no_wrap(
            text,
            bold(11.0),
            if chat.muted { p.muted } else { p.badge_text },
        );
        let w = (galley.size().x + 14.0).max(20.0);
        let badge_center = Pos2::new(right - w * 0.5, rect.bottom() - 25.0);
        let badge_rect = Rect::from_center_size(badge_center, vec2(w, 20.0));
        painter.rect_filled(
            badge_rect,
            CornerRadius::same(10),
            if chat.muted { p.chip_bg } else { p.badge },
        );
        painter.galley(
            badge_center - galley.size() * 0.5,
            galley,
            if chat.muted { p.muted } else { p.badge_text },
        );
        w
    } else {
        0.0
    };

    // Pin / lock marker.
    let mut pin_w = 0.0;
    if chat.pinned {
        let pin_center = Pos2::new(right - time_w - 13.0 - pin_w, rect.top() + 23.0);
        draw_icon(&painter, Icon::Pin, pin_center, 12.0, p.faint, 1.5);
        pin_w += 20.0;
    }
    if chat.locked {
        let lock_center = Pos2::new(right - time_w - 13.0 - pin_w, rect.top() + 23.0);
        draw_icon(&painter, Icon::Lock, lock_center, 12.0, p.accent, 1.5);
        pin_w += 20.0;
    }

    // Name, shortened with an ellipsis so it never runs into the time or pin.
    let name_max = (right - time_w - pin_w - 6.0 - text_left).max(20.0);
    let name_font = bold(15.0);
    let name_text = fit_text(&painter, &chat.name, name_font.clone(), name_max);
    let name_galley = painter.layout_no_wrap(name_text, name_font, p.heading);
    let name_clip = Rect::from_min_max(
        Pos2::new(text_left, rect.top() + 11.0),
        Pos2::new(text_left + name_max + 2.0, rect.top() + 33.0),
    );
    painter.with_clip_rect(name_clip).galley(
        Pos2::new(text_left, rect.top() + 12.0),
        name_galley,
        p.heading,
    );

    // Last message preview.
    let preview_text = if blocked {
        i18n::t(lang, "blocked_contact").to_string()
    } else if typing {
        i18n::t(lang, "typing").to_string()
    } else if chat.last_preview.is_empty() {
        i18n::t(lang, "no_messages").to_string()
    } else {
        chat.last_preview.clone()
    };
    let preview_color = if blocked {
        p.danger
    } else if typing {
        p.accent
    } else if chat.unread > 0 {
        if p.dark { c(0xD4DEE3) } else { c(0x3B4A54) }
    } else {
        p.muted
    };
    let preview_font = if typing { bold(13.5) } else { regular(13.5) };
    let preview_max = (right - badge_w - 8.0 - text_left).max(20.0);
    let preview_text = fit_text(&painter, &preview_text, preview_font.clone(), preview_max);
    let preview_galley = painter.layout_no_wrap(preview_text, preview_font, preview_color);
    let preview_clip = Rect::from_min_max(
        Pos2::new(text_left, rect.top() + 37.0),
        Pos2::new(text_left + preview_max + 2.0, rect.bottom() - 10.0),
    );
    painter.with_clip_rect(preview_clip).galley(
        Pos2::new(text_left, rect.top() + 38.0),
        preview_galley,
        preview_color,
    );

    let mut action: Option<RowAction> = None;
    resp.context_menu(|ui| {
        let pin_label = if chat.pinned {
            i18n::t(lang, "menu_unpin")
        } else {
            i18n::t(lang, "menu_pin")
        };
        if ui.button(pin_label).clicked() {
            action = Some(RowAction::Pin);
            ui.close();
        }
        let archive_label = if chat.archived {
            i18n::t(lang, "menu_unarchive")
        } else {
            i18n::t(lang, "menu_archive")
        };
        if ui.button(archive_label).clicked() {
            action = Some(RowAction::Archive);
            ui.close();
        }
        if chat.unread > 0 {
            if ui.button(i18n::t(lang, "menu_mark_read")).clicked() {
                action = Some(RowAction::MarkRead);
                ui.close();
            }
        } else if ui.button(i18n::t(lang, "menu_mark_unread")).clicked() {
            action = Some(RowAction::MarkUnread);
            ui.close();
        }
        ui.separator();
        let lock_label = if chat.locked {
            i18n::t(lang, "menu_unlock")
        } else {
            i18n::t(lang, "menu_lock")
        };
        if ui.button(lock_label).clicked() {
            action = Some(RowAction::Lock);
            ui.close();
        }
        if !chat.is_group {
            ui.separator();
            let block_label = if blocked {
                i18n::t(lang, "menu_unblock")
            } else {
                i18n::t(lang, "menu_block")
            };
            if ui.button(block_label).clicked() {
                action = Some(RowAction::ToggleBlock);
                ui.close();
            }
        }
    });

    (resp.clicked(), action)
}

#[allow(dead_code)]
fn message_bubble_legacy(
    ui: &mut Ui,
    msg: &Message,
    side: f32,
    show_sender: bool,
    p: &Palette,
) -> Option<String> {
    let avail_w = ui.available_width();
    let max_bubble_w = ((avail_w - side * 2.0) * 0.74).clamp(190.0, 560.0);
    let text_max_w = (max_bubble_w - 24.0).max(80.0);

    let (bubble_bg, text_color, meta_color, corners) = if msg.from_me {
        (
            p.bubble_out,
            p.bubble_out_text,
            p.meta_out,
            CornerRadius {
                nw: 12,
                ne: 12,
                sw: 12,
                se: 3,
            },
        )
    } else {
        (
            p.bubble_in,
            p.bubble_in_text,
            p.meta_in,
            CornerRadius {
                nw: 12,
                ne: 12,
                sw: 3,
                se: 12,
            },
        )
    };

    let painter = ui.painter().clone();
    let text_galley = painter.layout(msg.text.clone(), regular(15.0), text_color, text_max_w);
    let sender_galley = if show_sender {
        let sender_color = avatar_colors(color_for_id(&msg.sender_id)).0;
        let sender_color = if p.dark {
            theme::lerp_color(sender_color, Color32::WHITE, 0.25)
        } else {
            sender_color
        };
        Some((
            painter.layout_no_wrap(msg.sender_name.clone(), bold(13.0), sender_color),
            sender_color,
        ))
    } else {
        None
    };
    let sender_h = sender_galley
        .as_ref()
        .map(|(g, _)| g.size().y + 3.0)
        .unwrap_or(0.0);

    let time_str = format_clock(msg.timestamp);
    let time_color = if msg.status == MessageStatus::Failed {
        p.danger
    } else {
        meta_color
    };
    let time_galley = painter.layout_no_wrap(time_str, regular(11.0), time_color);
    let tick_space = if msg.from_me { 15.0 } else { 0.0 };
    let meta_w = time_galley.size().x + tick_space;

    let mut content_w = text_galley.size().x.max(meta_w);
    if let Some((sender, _)) = &sender_galley {
        content_w = content_w.max(sender.size().x);
    }
    let bubble_w = (content_w + 24.0).max(84.0).min(max_bubble_w + 0.5);
    let bubble_h = 8.0 + sender_h + text_galley.size().y + 3.0 + 15.0 + 6.0;
    let row_h = bubble_h + 6.0;

    let (row_rect, resp) = ui.allocate_exact_size(vec2(avail_w, row_h), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::Default);

    let x = if msg.from_me {
        row_rect.right() - side - bubble_w
    } else {
        row_rect.left() + side
    };
    let bubble_rect =
        Rect::from_min_size(Pos2::new(x, row_rect.top() + 3.0), vec2(bubble_w, bubble_h));

    if p.dark {
        painter.rect_filled(
            bubble_rect.translate(vec2(0.0, 1.0)),
            corners,
            Color32::from_black_alpha(55),
        );
    } else {
        painter.rect_filled(
            bubble_rect.translate(vec2(0.0, 1.0)),
            corners,
            Color32::from_black_alpha(14),
        );
    }
    painter.rect_filled(bubble_rect, corners, bubble_bg);

    if let Some((galley, color)) = sender_galley {
        painter.galley(
            Pos2::new(bubble_rect.left() + 12.0, bubble_rect.top() + 8.0),
            galley,
            color,
        );
    }
    painter.galley(
        Pos2::new(
            bubble_rect.left() + 12.0,
            bubble_rect.top() + 8.0 + sender_h,
        ),
        text_galley,
        text_color,
    );

    let footer_y = bubble_rect.bottom() - 6.0 - time_galley.size().y.max(11.0);
    let time_x = bubble_rect.right() - 12.0 - meta_w;
    painter.galley(Pos2::new(time_x, footer_y), time_galley, time_color);
    if msg.from_me {
        let icon_center = Pos2::new(bubble_rect.right() - 12.0 - 7.0, footer_y + 5.5);
        match msg.status {
            MessageStatus::Pending => {
                draw_icon(&painter, Icon::Clock, icon_center, 11.0, meta_color, 1.2);
            }
            MessageStatus::Sent => {
                draw_check_mark(&painter, icon_center, 5.6, meta_color, false, 1.35);
            }
            MessageStatus::Delivered => {
                draw_check_mark(&painter, icon_center, 5.8, meta_color, true, 1.25);
            }
            MessageStatus::Read => {
                draw_check_mark(&painter, icon_center, 5.8, p.blue_tick, true, 1.25);
            }
            MessageStatus::Failed => {
                draw_icon(
                    &painter,
                    Icon::Exclamation,
                    icon_center,
                    11.0,
                    p.danger,
                    1.3,
                );
            }
        }
    }

    let mut copy = false;
    resp.context_menu(|ui| {
        if ui.button("Copy text").clicked() {
            copy = true;
            ui.close();
        }
    });
    if copy { Some(msg.text.clone()) } else { None }
}

fn ellipsize_text(
    painter: &egui::Painter,
    text: &str,
    font: egui::FontId,
    color: Color32,
    max_w: f32,
) -> String {
    if painter
        .layout_no_wrap(text.to_string(), font.clone(), color)
        .size()
        .x
        <= max_w
    {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while chars.len() > 1 {
        chars.pop();
        let candidate = format!("{}…", chars.iter().collect::<String>());
        if painter
            .layout_no_wrap(candidate.clone(), font.clone(), color)
            .size()
            .x
            <= max_w
        {
            return candidate;
        }
    }
    "…".to_string()
}

fn invite_group_name(msg: &Message) -> String {
    msg.media
        .as_ref()
        .map(|m| {
            String::from_utf8_lossy(&m.file_enc_sha256)
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "WhatsApp group".to_string())
}

fn invite_code(msg: &Message) -> String {
    msg.media
        .as_ref()
        .map(|m| String::from_utf8_lossy(&m.media_key).to_string())
        .unwrap_or_default()
}

fn invite_admin(msg: &Message) -> String {
    msg.media
        .as_ref()
        .map(|m| String::from_utf8_lossy(&m.file_sha256).to_string())
        .unwrap_or_default()
}

fn invite_group_jid(msg: &Message) -> String {
    msg.media
        .as_ref()
        .map(|m| m.direct_path.clone())
        .unwrap_or_default()
}

fn invite_expiration(msg: &Message) -> i64 {
    msg.media
        .as_ref()
        .map(|m| m.file_length.min(i64::MAX as u64) as i64)
        .unwrap_or(0)
}

fn message_bubble(
    ui: &mut Ui,
    msg: &Message,
    side: f32,
    show_sender: bool,
    p: &Palette,
    texture: Option<&TextureHandle>,
    reply_sender: &str,
    playing: bool,
    audio_progress: Option<(f32, u64, u64)>,
    lang: Lang,
    is_pinned: bool,
) -> Option<BubbleAction> {
    let avail_w = ui.available_width();
    let max_bubble_w = ((avail_w - side * 2.0) * 0.74).clamp(190.0, 560.0);
    let text_max_w = (max_bubble_w - 24.0).max(80.0);

    let (bubble_bg, text_color, meta_color, corners) = if msg.from_me {
        (
            p.bubble_out,
            p.bubble_out_text,
            p.meta_out,
            CornerRadius {
                nw: 12,
                ne: 12,
                sw: 12,
                se: 3,
            },
        )
    } else {
        (
            p.bubble_in,
            p.bubble_in_text,
            p.meta_in,
            CornerRadius {
                nw: 12,
                ne: 12,
                sw: 3,
                se: 12,
            },
        )
    };

    let painter = ui.painter().clone();
    let key = if msg.wa_id.is_empty() {
        msg.id.clone()
    } else {
        msg.wa_id.clone()
    };
    let has_download = msg
        .media
        .as_ref()
        .is_some_and(|m| !m.direct_path.is_empty());
    let is_sticker = msg.kind == MediaKind::Sticker;
    let is_voice = msg.kind == MediaKind::Voice;
    let is_document = msg.kind == MediaKind::Document;
    let is_video = msg.kind == MediaKind::Video;
    let is_video_note = msg.kind == MediaKind::VideoNote;
    let is_group_invite = msg.kind == MediaKind::GroupInvite;
    let is_deleted = msg.deleted;
    let has_sticker_audio = is_sticker
        && msg
            .media
            .as_ref()
            .and_then(|m| m.audio.as_deref())
            .is_some();
    let sticker_tex = if is_sticker { texture } else { None };
    let image_tex = if msg.kind == MediaKind::Image {
        texture
    } else {
        None
    };
    let has_sticker_img = sticker_tex.is_some();
    let has_image_img = image_tex.is_some();

    let caption_text = match msg.kind {
        MediaKind::Image | MediaKind::Sticker => {
            let t = msg.text.trim();
            if t.is_empty() || t == "Photo" || t == "Sticker" {
                String::new()
            } else {
                msg.text.clone()
            }
        }
        MediaKind::Voice => String::new(),
        MediaKind::VideoNote => {
            let t = msg.text.trim();
            if t.is_empty() || t == "Video note" {
                String::new()
            } else {
                msg.text.clone()
            }
        }
        MediaKind::GroupInvite => {
            let title = invite_group_name(msg);
            let caption = msg.text.trim();
            if caption.is_empty() {
                format!("You are invited to join {title}")
            } else {
                format!("{title}\n{caption}")
            }
        }
        _ => msg.text.clone(),
    };
    let caption_galley = if caption_text.is_empty() {
        None
    } else {
        Some(painter.layout(
            caption_text,
            regular(if is_sticker { 13.0 } else { 15.0 }),
            text_color,
            text_max_w,
        ))
    };
    let body_max_w = if is_document || is_video || is_group_invite {
        (max_bubble_w - 96.0).max(60.0)
    } else {
        text_max_w
    };
    let body_text = if is_document {
        ellipsize_text(&painter, &msg.text, regular(15.0), text_color, body_max_w)
    } else {
        msg.text.clone()
    };
    let body_galley = if has_sticker_img || has_image_img || is_video_note || is_group_invite {
        caption_galley
    } else if is_voice {
        None
    } else {
        Some(painter.layout(body_text.clone(), regular(15.0), text_color, body_max_w))
    };
    let links: Vec<String> = if is_voice || is_deleted || is_sticker || is_group_invite {
        Vec::new()
    } else {
        extract_links(&body_text)
    };
    let links_h = if links.is_empty() {
        0.0
    } else {
        links.len() as f32 * 18.0 + 3.0
    };
    let reactions = if is_deleted {
        Vec::new()
    } else {
        aggregate_reactions(&msg.reactions)
    };
    let reactions_h = if reactions.is_empty() { 0.0 } else { 22.0 };

    let sender_galley = if show_sender {
        let sender_color = avatar_colors(color_for_id(&msg.sender_id)).0;
        let sender_color = if p.dark {
            theme::lerp_color(sender_color, Color32::WHITE, 0.25)
        } else {
            sender_color
        };
        Some((
            painter.layout_no_wrap(msg.sender_name.clone(), bold(13.0), sender_color),
            sender_color,
        ))
    } else {
        None
    };
    let sender_h = sender_galley
        .as_ref()
        .map(|(g, _)| g.size().y + 3.0)
        .unwrap_or(0.0);

    let has_reply = !msg.reply_to_id.is_empty() || !msg.reply_to_text.is_empty();
    let reply_text = if msg.reply_to_text.trim().is_empty() {
        "Message".to_string()
    } else {
        msg.reply_to_text.trim().to_string()
    };
    let reply_sender_text = if reply_sender.trim().is_empty() {
        "Message".to_string()
    } else {
        reply_sender.trim().to_string()
    };
    let reply_sender_galley = if has_reply {
        Some(painter.layout_no_wrap(reply_sender_text, bold(12.0), p.accent))
    } else {
        None
    };
    let reply_text_galley = if has_reply {
        Some(painter.layout(
            reply_text,
            regular(12.5),
            text_color,
            (max_bubble_w - 48.0).max(80.0),
        ))
    } else {
        None
    };
    let reply_text_h = reply_text_galley
        .as_ref()
        .map(|g| g.size().y)
        .unwrap_or(0.0);
    let reply_h = if has_reply {
        8.0 + 15.0 + reply_text_h + 6.0
    } else {
        0.0
    };
    let mention_galley = if msg.mentioned {
        Some(painter.layout_no_wrap("@ You were mentioned".to_string(), bold(12.0), p.accent))
    } else {
        None
    };
    let mention_h = if msg.mentioned { 19.0 } else { 0.0 };

    let mut img_size = egui::Vec2::ZERO;
    if let Some(tex) = image_tex {
        let s = tex.resolution_vec2();
        if s.x > 0.0 && s.y > 0.0 {
            let max_img_w = (max_bubble_w - 24.0).min(320.0);
            let scale = (max_img_w / s.x).min(320.0 / s.y).min(1.0);
            img_size = s * scale;
        }
    }
    let mut sticker_size = egui::Vec2::ZERO;
    if let Some(tex) = sticker_tex {
        let s = tex.resolution_vec2();
        if s.x > 0.0 && s.y > 0.0 {
            let scale = (150.0 / s.x).min(150.0 / s.y).min(1.0);
            sticker_size = s * scale;
        }
    }

    let time_str = format_clock(msg.timestamp);
    let tick_space = if msg.from_me { 15.0 } else { 0.0 };
    let overlay_meta = if has_sticker_img {
        Color32::WHITE
    } else {
        meta_color
    };
    let time_color = if msg.status == MessageStatus::Failed {
        p.danger
    } else {
        overlay_meta
    };
    let time_galley = painter.layout_no_wrap(time_str, regular(11.0), time_color);
    let meta_w = time_galley.size().x + tick_space;

    let text_h = body_galley.as_ref().map(|g| g.size().y).unwrap_or(0.0);
    let base_h = if has_sticker_img {
        sticker_size.y + if text_h > 0.0 { text_h + 4.0 } else { 0.0 }
    } else if has_image_img {
        img_size.y + if text_h > 0.0 { text_h + 5.0 } else { 0.0 }
    } else if is_voice {
        46.0
    } else if is_video_note {
        180.0 + if text_h > 0.0 { text_h + 5.0 } else { 0.0 }
    } else if is_document || is_video || is_group_invite {
        46.0f32.max(text_h + 14.0)
    } else {
        text_h
    };
    let mut body_h = base_h + links_h + reactions_h;
    body_h += reply_h + mention_h;

    let mut content_w = meta_w;
    if let Some(g) = &body_galley {
        let extra = if is_document || is_video || is_group_invite {
            56.0 + 12.0
        } else {
            0.0
        };
        content_w = content_w.max(g.size().x + extra);
    }
    if let Some(g) = &reply_text_galley {
        content_w = content_w.max(g.size().x + 22.0);
    }
    if let Some(g) = &mention_galley {
        content_w = content_w.max(g.size().x);
    }
    if has_image_img {
        content_w = content_w.max(img_size.x.max(80.0));
    }
    if has_sticker_img {
        content_w = content_w.max(sticker_size.x);
    }
    if is_video_note {
        content_w = content_w.max(180.0);
    }
    if is_voice || is_document || is_video || is_group_invite {
        content_w = content_w.max(214.0);
    }
    for link in &links {
        let g = painter.layout_no_wrap(link.clone(), regular(13.0), p.accent);
        content_w = content_w.max(g.size().x);
    }
    if !reactions.is_empty() {
        let mut row_w = 0.0;
        for (emoji, count, _) in &reactions {
            let g = painter.layout_no_wrap(emoji.clone(), regular(13.0), text_color);
            row_w += g.size().x + 18.0 + 4.0 + if *count > 1 { 10.0 } else { 0.0 };
        }
        content_w = content_w.max(row_w);
    }
    if let Some((g, _)) = &sender_galley {
        content_w = content_w.max(g.size().x);
    }
    let bubble_w = if has_sticker_img && !has_reply && !msg.mentioned {
        (sticker_size.x + 8.0).max(meta_w + 18.0).max(60.0)
    } else {
        (content_w + 24.0).max(84.0).min(max_bubble_w + 0.5)
    };
    let bubble_h = 8.0 + sender_h + body_h + 4.0 + 15.0 + 6.0;
    let row_h = bubble_h + 6.0;

    let clickable = is_voice
        || is_document
        || is_video
        || is_video_note
        || is_group_invite
        || ((msg.kind == MediaKind::Image || is_sticker)
            && texture.is_none()
            && has_download
            && msg.media_path.is_empty());
    let hover_tip = if is_voice {
        if msg.media_path.is_empty() {
            if has_download {
                Some("Download voice message")
            } else {
                None
            }
        } else {
            Some("Open voice message in the system player")
        }
    } else if is_video_note {
        if msg.media_path.is_empty() {
            if has_download {
                Some("Download video note")
            } else {
                None
            }
        } else {
            Some("Open video note")
        }
    } else if is_group_invite {
        Some("Join group")
    } else if is_document || is_video {
        if msg.media_path.is_empty() {
            if has_download {
                Some("Download media")
            } else {
                None
            }
        } else {
            Some(if is_video {
                "Open video in the system player"
            } else {
                "Open document"
            })
        }
    } else if clickable {
        Some(if is_sticker {
            "Download sticker"
        } else {
            "Download photo"
        })
    } else if (msg.kind == MediaKind::Image || is_sticker) && texture.is_some() {
        Some("Double click to view full screen")
    } else {
        None
    };

    let (row_rect, resp) = ui.allocate_exact_size(vec2(avail_w, row_h), Sense::click());
    let resp = if clickable {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp.on_hover_cursor(CursorIcon::Default)
    };
    let resp = if let Some(tip) = hover_tip {
        resp.on_hover_text(tip)
    } else {
        resp
    };

    let x = if msg.from_me {
        row_rect.right() - side - bubble_w
    } else {
        row_rect.left() + side
    };
    let bubble_rect =
        Rect::from_min_size(Pos2::new(x, row_rect.top() + 3.0), vec2(bubble_w, bubble_h));

    if !has_sticker_img {
        if p.dark {
            painter.rect_filled(
                bubble_rect.translate(vec2(0.0, 1.0)),
                corners,
                Color32::from_black_alpha(55),
            );
        } else {
            painter.rect_filled(
                bubble_rect.translate(vec2(0.0, 1.0)),
                corners,
                Color32::from_black_alpha(14),
            );
        }
        painter.rect_filled(bubble_rect, corners, bubble_bg);
    }

    if let Some((galley, color)) = sender_galley {
        painter.galley(
            Pos2::new(bubble_rect.left() + 12.0, bubble_rect.top() + 8.0),
            galley,
            color,
        );
    }
    let content_top = bubble_rect.top() + 8.0 + sender_h;
    let mut cursor_y = content_top;
    if let Some(g) = &mention_galley {
        painter.galley(
            Pos2::new(bubble_rect.left() + 12.0, cursor_y),
            g.clone(),
            p.accent,
        );
        cursor_y += 19.0;
    }
    if has_reply {
        let quote_rect = Rect::from_min_size(
            Pos2::new(bubble_rect.left() + 10.0, cursor_y),
            vec2((bubble_w - 20.0).max(40.0), (reply_h - 4.0).max(20.0)),
        );
        painter.rect_filled(
            quote_rect,
            CornerRadius::same(6),
            alpha(p.accent, if p.dark { 40 } else { 26 }),
        );
        painter.rect_filled(
            Rect::from_min_size(quote_rect.min, vec2(3.0, quote_rect.height())),
            CornerRadius::same(2),
            p.accent,
        );
        if let Some(g) = &reply_sender_galley {
            painter.galley(
                Pos2::new(quote_rect.left() + 9.0, quote_rect.top() + 4.0),
                g.clone(),
                p.accent,
            );
        }
        if let Some(g) = &reply_text_galley {
            painter.galley(
                Pos2::new(quote_rect.left() + 9.0, quote_rect.top() + 19.0),
                g.clone(),
                text_color,
            );
        }
        cursor_y += reply_h;
    }

    if let (Some(tex), true) = (sticker_tex, has_sticker_img) {
        let rect = Rect::from_min_size(Pos2::new(bubble_rect.left() + 4.0, cursor_y), sticker_size);
        painter.image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        if let Some(g) = &body_galley {
            painter.galley(
                Pos2::new(bubble_rect.left() + 8.0, cursor_y + sticker_size.y + 4.0),
                g.clone(),
                text_color,
            );
        }
    } else if let (Some(tex), true) = (image_tex, has_image_img) {
        let rect = Rect::from_min_size(Pos2::new(bubble_rect.left() + 12.0, cursor_y), img_size);
        painter.image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        if let Some(g) = &body_galley {
            painter.galley(
                Pos2::new(bubble_rect.left() + 12.0, cursor_y + img_size.y + 5.0),
                g.clone(),
                text_color,
            );
        }
    } else if is_video_note {
        let radius = 84.0_f32;
        let center = Pos2::new(bubble_rect.left() + 12.0 + radius, cursor_y + radius);
        let video_bg = if p.dark { c(0x1F2C34) } else { c(0xE9EDEF) };
        painter.circle_filled(center, radius, video_bg);
        painter.circle_stroke(center, radius, egui::Stroke::new(2.0, alpha(p.accent, 180)));
        let play_r = 26.0_f32;
        painter.circle_filled(
            center,
            play_r,
            alpha(p.accent, if p.dark { 220 } else { 210 }),
        );
        if msg.media_path.is_empty() {
            draw_icon(&painter, Icon::Download, center, 20.0, p.on_accent, 2.0);
        } else {
            draw_icon(
                &painter,
                Icon::Play,
                center + vec2(2.0, 0.0),
                22.0,
                p.on_accent,
                2.0,
            );
        }
        let secs = msg.media.as_ref().map(|m| m.duration).unwrap_or(0);
        if secs > 0 {
            let badge = format!("{}:{:02}", secs / 60, secs % 60);
            let g = painter.layout_no_wrap(badge, regular(11.0), Color32::WHITE);
            let br = Rect::from_min_size(
                Pos2::new(
                    center.x + radius - g.size().x - 26.0,
                    center.y + radius - g.size().y - 18.0,
                ),
                g.size() + vec2(14.0, 4.0),
            );
            painter.rect_filled(br, CornerRadius::same(8), Color32::from_black_alpha(120));
            painter.galley(br.min + vec2(7.0, 2.0), g, Color32::WHITE);
        }
        if let Some(g) = &body_galley {
            painter.galley(
                Pos2::new(bubble_rect.left() + 12.0, cursor_y + 180.0 + 5.0),
                g.clone(),
                text_color,
            );
        }
    } else if is_group_invite {
        let center = Pos2::new(bubble_rect.left() + 28.0, cursor_y + 23.0);
        painter.circle_filled(center, 16.0, alpha(p.accent, if p.dark { 70 } else { 40 }));
        draw_icon(&painter, Icon::Chats, center, 14.0, text_color, 1.5);
        if let Some(g) = &body_galley {
            let ty = cursor_y + (text_h.max(46.0) - text_h).max(0.0) * 0.5;
            painter.galley(
                Pos2::new(bubble_rect.left() + 56.0, ty),
                g.clone(),
                text_color,
            );
        }
    } else if is_document || is_video {
        let center = Pos2::new(bubble_rect.left() + 28.0, cursor_y + 23.0);
        painter.circle_filled(center, 16.0, alpha(p.accent, if p.dark { 70 } else { 40 }));
        let icon = if msg.media_path.is_empty() {
            Icon::Download
        } else if is_video {
            Icon::Play
        } else {
            Icon::Document
        };
        draw_icon(&painter, icon, center, 14.0, text_color, 1.5);
        if let Some(g) = &body_galley {
            let ty = cursor_y + (46.0 - text_h).max(0.0) * 0.5;
            painter.galley(
                Pos2::new(bubble_rect.left() + 56.0, ty),
                g.clone(),
                text_color,
            );
        }
    } else if is_voice {
        let play_center = Pos2::new(bubble_rect.left() + 12.0 + 16.0, cursor_y + 23.0);
        painter.circle_filled(
            play_center,
            16.0,
            alpha(p.accent, if p.dark { 70 } else { 40 }),
        );
        if msg.media_path.is_empty() {
            draw_icon(&painter, Icon::Download, play_center, 13.0, text_color, 1.5);
        } else if playing {
            draw_icon(&painter, Icon::Stop, play_center, 12.0, text_color, 1.5);
        } else {
            draw_icon(&painter, Icon::Play, play_center, 14.0, text_color, 1.2);
        }
        let bars_left = bubble_rect.left() + 56.0;
        let bars_right = bubble_rect.right() - 66.0;
        let bar_count = 18usize;
        let step = ((bars_right - bars_left) / bar_count as f32).max(2.5);
        let wave_color = if p.dark {
            alpha(meta_color, 190)
        } else {
            alpha(meta_color, 170)
        };
        let frac = audio_progress.map(|(f, _, _)| f).unwrap_or(0.0);
        for i in 0..bar_count {
            let phase = (i as f32 * 1.7).sin().abs() * 0.65 + 0.35;
            let pulse = if playing && ((i as f32 / bar_count as f32) - frac).abs() < 0.08 {
                1.18
            } else {
                1.0
            };
            let h = (4.0 + phase * 20.0) * pulse;
            let bx = bars_left + i as f32 * step;
            let bar = Rect::from_min_max(
                Pos2::new(bx, play_center.y - h * 0.5),
                Pos2::new(bx + 2.4, play_center.y + h * 0.5),
            );
            let color = if playing && (i as f32 / bar_count as f32) <= frac {
                p.accent
            } else {
                wave_color
            };
            painter.rect_filled(bar, CornerRadius::same(2), color);
        }
        if playing {
            let track = Rect::from_min_size(
                Pos2::new(bars_left, play_center.y + 15.0),
                vec2(bars_right - bars_left, 3.0),
            );
            painter.rect_filled(track, CornerRadius::same(2), alpha(meta_color, 60));
            let fill = Rect::from_min_size(track.min, vec2(track.width() * frac, track.height()));
            painter.rect_filled(fill, CornerRadius::same(2), p.accent);
        }
        let secs = if playing {
            audio_progress
                .map(|(_, elapsed, _)| elapsed)
                .unwrap_or_else(|| msg.media.as_ref().map(|m| m.duration as u64).unwrap_or(0))
        } else {
            msg.media.as_ref().map(|m| m.duration as u64).unwrap_or(0)
        };
        let total = msg.media.as_ref().map(|m| m.duration).unwrap_or(0);
        let duration = if playing {
            format!(
                "{}:{:02} / {}:{:02}",
                secs / 60,
                secs % 60,
                total / 60,
                total % 60
            )
        } else {
            format!("{}:{:02}", secs / 60, secs % 60)
        };
        let dur_galley = painter.layout_no_wrap(duration, regular(12.0), meta_color);
        let dur_pos = Pos2::new(
            bubble_rect.right() - 12.0 - dur_galley.size().x,
            play_center.y - dur_galley.size().y * 0.5,
        );
        painter.galley(dur_pos, dur_galley, meta_color);
    } else if let Some(g) = &body_galley {
        painter.galley(
            Pos2::new(bubble_rect.left() + 12.0, cursor_y),
            g.clone(),
            text_color,
        );
    }

    // Links and reactions sit below the main content.
    let mut extra_y = cursor_y + base_h;
    let mut link_action: Option<BubbleAction> = None;
    if !links.is_empty() {
        extra_y += 3.0;
        for (idx, url) in links.iter().enumerate() {
            let galley = painter.layout_no_wrap(url.clone(), regular(13.0), p.accent);
            let w = (galley.size().x + 2.0).min((bubble_w - 24.0).max(20.0));
            let rect =
                Rect::from_min_size(Pos2::new(bubble_rect.left() + 12.0, extra_y), vec2(w, 17.0));
            painter.galley(Pos2::new(rect.left(), rect.top()), galley, p.accent);
            let underline_y = rect.bottom() - 2.0;
            painter.line_segment(
                [
                    Pos2::new(rect.left(), underline_y),
                    Pos2::new(rect.right(), underline_y),
                ],
                Stroke::new(1.0, alpha(p.accent, 160)),
            );
            let resp = ui
                .interact(
                    rect,
                    ui.id().with(("link", key.as_str(), idx)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(url);
            if resp.clicked() {
                link_action = Some(BubbleAction::OpenLink(url.clone()));
            }
            extra_y += 18.0;
        }
    }
    if !reactions.is_empty() {
        let mut x = bubble_rect.left() + 12.0;
        let y = extra_y + 3.0;
        for (emoji, count, mine) in &reactions {
            let g = painter.layout_no_wrap(emoji.clone(), regular(13.0), text_color);
            let has_count = *count > 1;
            let label = if has_count {
                format!(" {count}")
            } else {
                String::new()
            };
            let lg = painter.layout_no_wrap(
                label,
                regular(11.0),
                if *mine { p.accent } else { text_color },
            );
            let w = g.size().x + lg.size().x + 16.0;
            let pill = Rect::from_min_size(Pos2::new(x, y), vec2(w, 20.0));
            painter.rect_filled(
                pill,
                CornerRadius::same(10),
                alpha(p.accent, if *mine { 70 } else { 30 }),
            );
            painter.galley(
                Pos2::new(pill.left() + 7.0, pill.top() + 2.0),
                g,
                text_color,
            );
            if has_count {
                painter.galley(
                    Pos2::new(pill.left() + 7.0 + 16.0, pill.top() + 4.0),
                    lg,
                    if *mine { p.accent } else { text_color },
                );
            }
            x += w + 4.0;
        }
        extra_y += reactions_h;
    }
    let _ = extra_y;
    if has_sticker_audio {
        let audio_center = Pos2::new(bubble_rect.left() + 19.0, bubble_rect.bottom() - 19.0);
        let audio_rect = Rect::from_center_size(audio_center, vec2(28.0, 28.0));
        painter.circle_filled(audio_center, 13.0, Color32::from_black_alpha(125));
        if playing {
            if let Some((frac, elapsed, total)) = audio_progress {
                let mut arc = Vec::new();
                for i in 0..=24 {
                    let angle = -std::f32::consts::FRAC_PI_2
                        + std::f32::consts::TAU * frac * i as f32 / 24.0;
                    arc.push(Pos2::new(
                        audio_center.x + angle.cos() * 14.5,
                        audio_center.y + angle.sin() * 14.5,
                    ));
                }
                painter.add(Shape::line(arc, Stroke::new(2.6, p.accent)));
                let label = format!("{}:{:02}", elapsed / 60, elapsed % 60);
                let galley = painter.layout_no_wrap(label, regular(10.0), Color32::WHITE);
                painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(audio_center.x + 15.0, audio_center.y - 8.0),
                        galley.size() + vec2(6.0, 4.0),
                    ),
                    CornerRadius::same(6),
                    Color32::from_black_alpha(130),
                );
                painter.galley(
                    Pos2::new(audio_center.x + 18.0, audio_center.y - 6.0),
                    galley,
                    Color32::WHITE,
                );
                let _ = total;
            }
        }
        let icon = if msg.audio_path.is_empty() {
            Icon::Download
        } else if playing {
            Icon::Stop
        } else {
            Icon::Play
        };
        draw_icon(&painter, icon, audio_center, 13.0, Color32::WHITE, 1.3);
        let resp = ui
            .interact(
                audio_rect,
                ui.id().with(("sticker-audio", key.as_str())),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Play sticker audio");
        if resp.clicked() {
            return Some(BubbleAction::PlayStickerAudio(key.clone()));
        }
    }

    let footer_y = bubble_rect.bottom() - 6.0 - time_galley.size().y.max(11.0);
    let time_x = bubble_rect.right() - 12.0 - meta_w;
    if has_sticker_img {
        let pill = Rect::from_min_size(
            Pos2::new(time_x - 4.0, footer_y - 1.0),
            vec2(meta_w + 8.0, 14.0),
        );
        painter.rect_filled(pill, CornerRadius::same(7), Color32::from_black_alpha(105));
    }
    painter.galley(Pos2::new(time_x, footer_y), time_galley, time_color);
    if msg.from_me {
        let icon_center = Pos2::new(bubble_rect.right() - 12.0 - 7.0, footer_y + 5.5);
        match msg.status {
            MessageStatus::Pending => {
                draw_icon(&painter, Icon::Clock, icon_center, 11.0, overlay_meta, 1.2);
            }
            MessageStatus::Sent => {
                draw_check_mark(&painter, icon_center, 5.6, overlay_meta, false, 1.35);
            }
            MessageStatus::Delivered => {
                draw_check_mark(&painter, icon_center, 5.8, overlay_meta, true, 1.25);
            }
            MessageStatus::Read => {
                draw_check_mark(&painter, icon_center, 5.8, p.blue_tick, true, 1.25);
            }
            MessageStatus::Failed => {
                draw_icon(
                    &painter,
                    Icon::Exclamation,
                    icon_center,
                    11.0,
                    p.danger,
                    1.3,
                );
            }
        }
    }

    if resp.double_clicked() && (msg.kind == MediaKind::Image || is_sticker) && texture.is_some() {
        return Some(BubbleAction::OpenImage(key.clone()));
    }
    if resp.clicked() {
        if is_voice {
            if msg.media_path.is_empty() {
                if has_download {
                    return Some(BubbleAction::Download(key));
                }
            } else {
                return Some(BubbleAction::PlayVoice(key));
            }
        } else if is_video_note {
            if msg.media_path.is_empty() {
                if has_download {
                    return Some(BubbleAction::Download(key));
                }
            } else {
                return Some(BubbleAction::OpenFile(key));
            }
        } else if is_group_invite {
            return Some(BubbleAction::JoinGroupInvite {
                group_jid: invite_group_jid(msg),
                code: invite_code(msg),
                expiration: invite_expiration(msg),
                admin_jid: invite_admin(msg),
            });
        } else if is_document || is_video {
            if msg.media_path.is_empty() {
                if has_download {
                    return Some(BubbleAction::Download(key));
                }
            } else {
                return Some(BubbleAction::OpenFile(key));
            }
        } else if clickable {
            return Some(BubbleAction::Download(key));
        }
    }
    if let Some(action) = link_action {
        return Some(action);
    }

    let mut menu_action: Option<BubbleAction> = None;
    let mut copy = false;
    let has_copy = !msg.text.is_empty()
        && !is_voice
        && !is_deleted
        && !(is_sticker && !has_sticker_img && msg.text == "Sticker");
    let can_save = (msg.kind == MediaKind::Image || is_sticker) && !msg.media_path.is_empty();
    resp.context_menu(|ui| {
        if !is_deleted {
            ui.horizontal(|ui| {
                for emoji in ["👍", "❤️", "😂", "😮", "😢", "🙏"] {
                    if ui
                        .add(egui::Button::new(RichText::new(emoji).size(17.0)).frame(false))
                        .on_hover_text("React")
                        .clicked()
                    {
                        menu_action = Some(BubbleAction::React(key.clone(), emoji.to_string()));
                        ui.close();
                    }
                }
            });
            ui.separator();
            if ui.button(i18n::t(lang, "msg_reply")).clicked() {
                menu_action = Some(BubbleAction::Reply(key.clone()));
                ui.close();
            }
            if !msg.wa_id.is_empty() {
                let pin_label = if is_pinned {
                    i18n::t(lang, "msg_unpin")
                } else {
                    i18n::t(lang, "msg_pin")
                };
                if ui.button(pin_label).clicked() {
                    menu_action = Some(BubbleAction::PinMessage(key.clone(), !is_pinned));
                    ui.close();
                }
            }
        }
        if has_copy && ui.button(i18n::t(lang, "msg_copy")).clicked() {
            copy = true;
            ui.close();
        }
        if can_save {
            let label = if is_sticker {
                "Save sticker"
            } else {
                "Save photo"
            };
            if ui.button(label).clicked() {
                menu_action = Some(BubbleAction::SaveMedia(key.clone(), msg.kind));
                ui.close();
            }
        }
        if msg.from_me && ui.button(i18n::t(lang, "msg_edit")).clicked() {
            menu_action = Some(BubbleAction::Edit(key.clone()));
            ui.close();
        }
        if ui.button(i18n::t(lang, "msg_delete_me")).clicked() {
            menu_action = Some(BubbleAction::DeleteLocal(key.clone()));
            ui.close();
        }
        if !is_deleted
            && !msg.wa_id.is_empty()
            && ui.button(i18n::t(lang, "msg_delete_all")).clicked()
        {
            menu_action = Some(BubbleAction::DeleteEveryone(key.clone()));
            ui.close();
        }
    });
    if let Some(action) = menu_action {
        return Some(action);
    }
    if copy {
        Some(BubbleAction::Copy(msg.text.clone()))
    } else {
        None
    }
}

fn extract_links(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.split_whitespace() {
        let trimmed = raw.trim_matches(|c: char| {
            matches!(
                c,
                '(' | ')'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | '<'
                    | '>'
                    | '"'
                    | ','
                    | '.'
                    | ';'
                    | ':'
                    | '!'
                    | '?'
            )
        });
        if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
            && trimmed.len() > 8
            && !out.iter().any(|existing| existing == trimmed)
        {
            out.push(trimmed.to_string());
            if out.len() >= 3 {
                break;
            }
        }
    }
    out
}

fn aggregate_reactions(reactions: &[(String, String)]) -> Vec<(String, usize, bool)> {
    let mut out: Vec<(String, usize, bool)> = Vec::new();
    for (sender, emoji) in reactions {
        if emoji.trim().is_empty() {
            continue;
        }
        let mine = sender == "me";
        if let Some(entry) = out.iter_mut().find(|(existing, _, _)| existing == emoji) {
            entry.1 += 1;
            entry.2 = entry.2 || mine;
        } else {
            out.push((emoji.clone(), 1, mine));
        }
    }
    out
}

/// Draw a grid of consecutive photos from one sender like a WhatsApp album.
fn album_bubble(
    ui: &mut Ui,
    msgs: &[Message],
    items: &[(String, Option<TextureHandle>)],
    side: f32,
    show_sender: bool,
    p: &Palette,
) -> Vec<BubbleAction> {
    let mut actions = Vec::new();
    if msgs.is_empty() || items.is_empty() {
        return actions;
    }
    let first = &msgs[0];
    let last = &msgs[msgs.len() - 1];
    let avail_w = ui.available_width();
    let max_bubble_w = ((avail_w - side * 2.0) * 0.74).clamp(190.0, 560.0);
    let visible = msgs.len().min(4);
    let cols = if visible <= 1 {
        1
    } else if visible == 2 {
        2
    } else {
        2
    };
    let rows_count = (visible + cols - 1) / cols;
    let gap = 3.0;
    let inner_w = (max_bubble_w - 24.0).max(120.0);
    let cell_w = ((inner_w - gap * (cols as f32 - 1.0)) / cols as f32).max(40.0);
    let cell_h = cell_w * 0.78;
    let grid_h = cell_h * rows_count as f32 + gap * (rows_count as f32 - 1.0);
    let sender_galley = if show_sender {
        let sender_color = avatar_colors(color_for_id(&first.sender_id)).0;
        let sender_color = if p.dark {
            theme::lerp_color(sender_color, Color32::WHITE, 0.25)
        } else {
            sender_color
        };
        Some((
            ui.painter()
                .layout_no_wrap(first.sender_name.clone(), bold(13.0), sender_color),
            sender_color,
        ))
    } else {
        None
    };
    let sender_h = sender_galley
        .as_ref()
        .map(|(g, _)| g.size().y + 3.0)
        .unwrap_or(0.0);
    let caption_text = {
        let t = last.text.trim();
        if t.is_empty() || t == "Photo" {
            String::new()
        } else {
            last.text.clone()
        }
    };
    let caption_galley = if caption_text.is_empty() {
        None
    } else {
        Some(
            ui.painter()
                .layout(caption_text, regular(14.0), p.bubble_in_text, inner_w),
        )
    };
    let caption_h = caption_galley
        .as_ref()
        .map(|g| g.size().y + 4.0)
        .unwrap_or(0.0);
    let time_str = format_clock(last.timestamp);
    let time_galley = ui
        .painter()
        .layout_no_wrap(time_str, regular(11.0), p.meta_in);
    let tick_space = if last.from_me { 15.0 } else { 0.0 };
    let meta_w = time_galley.size().x + tick_space;
    let bubble_w = (inner_w + 24.0).min(max_bubble_w + 0.5).max(160.0);
    let bubble_h = 8.0 + sender_h + grid_h + caption_h + 4.0 + 15.0 + 6.0;
    let row_h = bubble_h + 6.0;
    let (row_rect, _) = ui.allocate_exact_size(vec2(avail_w, row_h), Sense::hover());
    let x = if first.from_me {
        row_rect.right() - side - bubble_w
    } else {
        row_rect.left() + side
    };
    let bubble_rect =
        Rect::from_min_size(Pos2::new(x, row_rect.top() + 3.0), vec2(bubble_w, bubble_h));
    let corners = if first.from_me {
        CornerRadius {
            nw: 12,
            ne: 12,
            sw: 12,
            se: 3,
        }
    } else {
        CornerRadius {
            nw: 12,
            ne: 12,
            sw: 3,
            se: 12,
        }
    };
    let painter = ui.painter().clone();
    if p.dark {
        painter.rect_filled(
            bubble_rect.translate(vec2(0.0, 1.0)),
            corners,
            Color32::from_black_alpha(55),
        );
    } else {
        painter.rect_filled(
            bubble_rect.translate(vec2(0.0, 1.0)),
            corners,
            Color32::from_black_alpha(14),
        );
    }
    painter.rect_filled(bubble_rect, corners, p.bubble_in);
    if let Some((galley, color)) = sender_galley {
        painter.galley(
            Pos2::new(bubble_rect.left() + 12.0, bubble_rect.top() + 8.0),
            galley,
            color,
        );
    }
    let grid_top = bubble_rect.top() + 8.0 + sender_h;
    for i in 0..visible {
        let col = i % cols;
        let row = i / cols;
        let cell = Rect::from_min_size(
            Pos2::new(
                bubble_rect.left() + 12.0 + col as f32 * (cell_w + gap),
                grid_top + row as f32 * (cell_h + gap),
            ),
            vec2(cell_w, cell_h),
        );
        painter.rect_filled(cell, CornerRadius::same(4), p.chip_bg);
        let (key, texture) = &items[i];
        if let Some(tex) = texture {
            let s = tex.resolution_vec2();
            let scale = (cell.width() / s.x.max(1.0)).min(cell.height() / s.y.max(1.0));
            let draw_size = s * scale;
            let img_rect = Rect::from_center_size(cell.center(), draw_size);
            painter.image(
                tex.id(),
                img_rect,
                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            let center = cell.center();
            draw_icon(&painter, Icon::Download, center, 18.0, p.muted, 1.6);
        }
        if i == visible - 1 && msgs.len() > 4 {
            painter.rect_filled(cell, CornerRadius::same(4), Color32::from_black_alpha(120));
            painter.text(
                cell.center(),
                Align2::CENTER_CENTER,
                format!("+{}", msgs.len() - 4),
                bold(20.0),
                Color32::WHITE,
            );
        }
        let resp = ui
            .interact(
                cell,
                ui.id().with(("album-thumb", key.as_str())),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if resp.double_clicked() && texture.is_some() {
            actions.push(BubbleAction::OpenImage(key.clone()));
        } else if resp.clicked() {
            let m = &msgs[i];
            let has_download = m
                .media
                .as_ref()
                .is_some_and(|md| !md.direct_path.is_empty());
            if texture.is_none() && has_download && m.media_path.is_empty() {
                actions.push(BubbleAction::Download(key.clone()));
            }
        }
        resp.context_menu(|ui| {
            if !msgs[i].media_path.is_empty() && ui.button("Save photo").clicked() {
                actions.push(BubbleAction::SaveMedia(key.clone(), MediaKind::Image));
                ui.close();
            }
            if ui.button("Delete for me").clicked() {
                actions.push(BubbleAction::DeleteLocal(key.clone()));
                ui.close();
            }
        });
    }
    if let Some(g) = &caption_galley {
        painter.galley(
            Pos2::new(bubble_rect.left() + 12.0, grid_top + grid_h + 4.0),
            g.clone(),
            p.bubble_in_text,
        );
    }
    let footer_y = bubble_rect.bottom() - 6.0 - time_galley.size().y.max(11.0);
    let time_x = bubble_rect.right() - 12.0 - meta_w;
    painter.galley(Pos2::new(time_x, footer_y), time_galley, p.meta_in);
    if last.from_me {
        let icon_center = Pos2::new(bubble_rect.right() - 12.0 - 7.0, footer_y + 5.5);
        match last.status {
            MessageStatus::Pending => {
                draw_icon(&painter, Icon::Clock, icon_center, 11.0, p.meta_in, 1.2);
            }
            MessageStatus::Sent => {
                draw_check_mark(&painter, icon_center, 5.6, p.meta_in, false, 1.35);
            }
            MessageStatus::Delivered => {
                draw_check_mark(&painter, icon_center, 5.8, p.meta_in, true, 1.25);
            }
            MessageStatus::Read => {
                draw_check_mark(&painter, icon_center, 5.8, p.blue_tick, true, 1.25);
            }
            MessageStatus::Failed => {
                draw_icon(
                    &painter,
                    Icon::Exclamation,
                    icon_center,
                    11.0,
                    p.danger,
                    1.3,
                );
            }
        }
    }
    actions
}

fn typing_bubble(ui: &mut Ui, chat: &Chat, side: f32, p: &Palette) {
    let avail_w = ui.available_width();
    let (row_rect, _) = ui.allocate_exact_size(vec2(avail_w, 48.0), Sense::hover());
    let bubble_rect = Rect::from_min_size(
        Pos2::new(row_rect.left() + side, row_rect.top() + 4.0),
        vec2(66.0, 38.0),
    );
    let corners = CornerRadius {
        nw: 12,
        ne: 12,
        sw: 3,
        se: 12,
    };
    let painter = ui.painter();
    if p.dark {
        painter.rect_filled(
            bubble_rect.translate(vec2(0.0, 1.0)),
            corners,
            Color32::from_black_alpha(55),
        );
    } else {
        painter.rect_filled(
            bubble_rect.translate(vec2(0.0, 1.0)),
            corners,
            Color32::from_black_alpha(14),
        );
    }
    painter.rect_filled(bubble_rect, corners, p.bubble_in);
    let t = ui.ctx().input(|i| i.time);
    for i in 0..3 {
        let phase = (t * 5.0 - i as f64 * 0.55).sin() as f32 * 0.5 + 0.5;
        let color = theme::lerp_color(p.meta_in, p.bubble_in_text, phase * 0.9);
        painter.circle_filled(
            Pos2::new(
                bubble_rect.left() + 19.0 + i as f32 * 14.0,
                bubble_rect.center().y + (phase - 0.5) * -4.0,
            ),
            3.6,
            color,
        );
    }
    let _ = chat;
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(60));
}

fn same_user(a: &str, b: &str) -> bool {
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

fn fit_text(painter: &egui::Painter, text: &str, font: egui::FontId, max_width: f32) -> String {
    if painter
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x
        <= max_width
    {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let mid = (low + high + 1) / 2;
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        if painter
            .layout_no_wrap(candidate, font.clone(), Color32::WHITE)
            .size()
            .x
            <= max_width
        {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut out: String = chars[..low].iter().collect();
    out.push('…');
    out
}

fn emoji_chip(ui: &mut Ui, emoji: &str, p: &Palette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 30.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), p.hover);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        emoji,
        regular(20.0),
        p.text,
    );
    resp.clicked()
}
