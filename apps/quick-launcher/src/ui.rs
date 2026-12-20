use crate::bridge::EditorSelectionState;
use crate::catalog::{CatalogItem, ItemKind};
use crate::state::{AppConfig, HotkeyPreset};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

pub const BAR_HEIGHT: f32 = 42.0;
pub const COMPACT_WIDTH: f32 = 424.0;
pub const WARNING_WIDTH: f32 = 228.0;
pub const CANVAS_WIDTH: f32 = 424.0;
pub const CANVAS_HEIGHT: f32 = 420.0;
pub const MAX_VISIBLE_ROWS: usize = 8;
pub const ROW_HEIGHT: f32 = 28.0;

pub const BG_BAR: Color32 = Color32::from_rgb(18, 18, 20);
pub const BG_LIST: Color32 = Color32::from_rgb(28, 28, 31);
pub const BG_WARN: Color32 = Color32::from_rgb(76, 76, 79);
pub const BG_SETTINGS: Color32 = Color32::from_rgb(24, 24, 27);
pub const BORDER_COL: Color32 = Color32::from_rgb(132, 134, 142);
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(28, 126, 214);
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(46, 174, 248);
pub const ICON_DIM: Color32 = Color32::from_rgb(205, 207, 214);
pub const ICON_BRIGHT: Color32 = Color32::from_rgb(245, 246, 250);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(154, 158, 168);

#[derive(Clone, Debug)]
pub enum UiAction {
    RunSelected,
    RunIndex(usize),
    CopyFrame,
    SavePng,
    SavePreset,
    ToggleSettings,
    Close,
    ToggleFavorite(String),
    SetAlias(String, String),
    ClearAlias(String),
    PickPresetsFolder,
    ClearPresetsFolder,
    ChangeHotkey(HotkeyPreset),
    ToggleStartup(bool),
    Reconnect,
}

pub struct UiViewState<'a> {
    pub selection: &'a EditorSelectionState,
    pub query: &'a mut String,
    pub matches: &'a [&'a CatalogItem],
    pub selected_idx: &'a mut usize,
    pub settings_open: bool,
    pub cfg: &'a AppConfig,
    pub alias_draft: &'a mut String,
    pub status_msg: &'a str,
    pub request_search_focus: bool,
    pub run_at_startup: bool,
}

/// Computes the exact logical window size for the current mode so the frameless popup fits tightly.
pub fn desired_window_size(
    has_layer: bool,
    connected: bool,
    query_empty: bool,
    match_count: usize,
    settings_open: bool,
    has_status: bool,
) -> Vec2 {
    if settings_open {
        let mut h = BAR_HEIGHT + 216.0;
        if has_layer && !query_empty {
            let rows = match_count.min(5);
            h += 24.0 + (rows as f32) * ROW_HEIGHT + 8.0;
        }
        if has_status {
            h += 26.0;
        }
        return Vec2::new(COMPACT_WIDTH, h);
    }

    if !connected || !has_layer {
        let w = if !connected { 340.0 } else { WARNING_WIDTH };
        return Vec2::new(w, BAR_HEIGHT + 30.0);
    }

    let mut h = BAR_HEIGHT;
    if !query_empty {
        let rows = match_count.min(MAX_VISIBLE_ROWS);
        h += 24.0 + (rows.max(1) as f32) * ROW_HEIGHT + 8.0;
    }
    if has_status {
        h += 26.0;
    }
    Vec2::new(COMPACT_WIDTH, h)
}

pub fn render_overlay(ctx: &egui::Context, view: &mut UiViewState<'_>) -> (Vec<UiAction>, Vec2) {
    let mut actions = Vec::new();
    let has_layer = view.selection.connected && view.selection.has_comp && view.selection.selected_layers > 0;
    let query_non_empty = !view.query.trim().is_empty();

    // Global keyboard navigation inside the overlay
    let (press_down, press_up, press_enter, press_esc) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });

    if press_esc {
        actions.push(UiAction::Close);
    }
    if has_layer && !view.matches.is_empty() {
        let last = view.matches.len() - 1;
        if press_down {
            *view.selected_idx = (*view.selected_idx + 1).min(last);
        }
        if press_up {
            *view.selected_idx = view.selected_idx.saturating_sub(1);
        }
        if press_enter && !view.settings_open {
            actions.push(UiAction::RunSelected);
        }
    } else if press_enter && !view.settings_open && !query_non_empty {
        actions.push(UiAction::Close);
    }

    let card_size = desired_window_size(
        has_layer,
        view.selection.connected,
        !query_non_empty,
        view.matches.len(),
        view.settings_open,
        !view.status_msg.is_empty(),
    );
    let card_w = card_size.x;
    let mut actual_card_h = card_size.y;

    // Transparent full canvas so the OS/OpenGL window NEVER resizes while typing (zero flicker!).
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
        .show(ctx, |ui| {
            let card_frame = egui::Frame::NONE
                .fill(BG_BAR)
                .stroke(Stroke::new(1.0_f32, BORDER_COL))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(egui::Margin::ZERO);

            let card_resp = ui
                .allocate_ui(Vec2::new(card_w, ui.available_height()), |ui| {
                    ui.set_min_width(card_w);
                    ui.set_max_width(card_w);
                    card_frame.show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        ui.set_width(card_w - 2.0);

                        // ------------------------------------------------------------------ Top Bar
                        let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(card_w - 2.0, BAR_HEIGHT), Sense::hover());
                        ui.painter().rect_filled(bar_rect, 0.0, BG_BAR);

        let icon_w = 34.0;
        let accent_w = 40.0;
        let right_strip_w = icon_w * 4.0 + accent_w;

        if has_layer {
            // Left magnifying glass icon
            let search_icon_rect = Rect::from_min_size(bar_rect.min + Vec2::new(6.0, 5.0), Vec2::new(30.0, 32.0));
            paint_search_icon(ui.painter(), search_icon_rect);

            // Borderless auto-focused search box
            let input_left = bar_rect.min.x + 40.0;
            let input_right = (bar_rect.max.x - right_strip_w - 6.0).max(input_left + 80.0);
            let input_rect = Rect::from_min_max(
                Pos2::new(input_left, bar_rect.min.y + 8.0),
                Pos2::new(input_right, bar_rect.max.y - 8.0),
            );
            let mut te_ui = ui.new_child(egui::UiBuilder::new().max_rect(input_rect));
            let te = egui::TextEdit::singleline(view.query)
                .id_salt("ql-search-input")
                .frame(false)
                .desired_width(input_rect.width())
                .font(FontId::proportional(15.5))
                .text_color(ICON_BRIGHT)
                .hint_text(egui::RichText::new("Search effects, presets...").color(Color32::from_rgb(100, 104, 114)));
            let resp = te_ui.add(te);
            if view.request_search_focus {
                resp.request_focus();
            }
            if resp.changed() {
                *view.selected_idx = 0;
            }
        }

        // Right icon strip (or full centered strip in no-layer warning mode)
        let strip_start_x = if has_layer {
            bar_rect.max.x - right_strip_w
        } else {
            bar_rect.min.x + ((bar_rect.width() - right_strip_w) * 0.5).max(0.0)
        };

        let mut cx = strip_start_x;
        let btn_h = BAR_HEIGHT;

        // 1. Camera (Copy Frame)
        let cam_rect = Rect::from_min_size(Pos2::new(cx, bar_rect.min.y), Vec2::new(icon_w, btn_h));
        if icon_button(ui, cam_rect, "ql-cam", "Copy current frame to clipboard", false, paint_camera_icon) {
            actions.push(UiAction::CopyFrame);
        }
        cx += icon_w;

        // 2. Image (Save PNG)
        let img_rect = Rect::from_min_size(Pos2::new(cx, bar_rect.min.y), Vec2::new(icon_w, btn_h));
        if icon_button(ui, img_rect, "ql-png", "Save current frame as PNG", false, paint_image_icon) {
            actions.push(UiAction::SavePng);
        }
        cx += icon_w;

        // 3. Save Preset
        let save_rect = Rect::from_min_size(Pos2::new(cx, bar_rect.min.y), Vec2::new(icon_w, btn_h));
        if icon_button(ui, save_rect, "ql-save", "Save selected setup as .ecpreset", false, paint_save_icon) {
            actions.push(UiAction::SavePreset);
        }
        cx += icon_w;

        // 4. Gear (Settings / Favorites / Aliases)
        let gear_rect = Rect::from_min_size(Pos2::new(cx, bar_rect.min.y), Vec2::new(icon_w, btn_h));
        if icon_button(ui, gear_rect, "ql-gear", "Favorites, aliases, presets folder & hotkey", view.settings_open, paint_gear_icon) {
            actions.push(UiAction::ToggleSettings);
        }
        cx += icon_w;

        // Subtle divider before accent badge
        ui.painter().line_segment(
            [Pos2::new(cx, bar_rect.min.y + 4.0), Pos2::new(cx, bar_rect.max.y - 4.0)],
            Stroke::new(1.0_f32, Color32::from_rgb(46, 48, 54)),
        );

        // 5. Blue Accent button (Apply top match when typing, or Close)
        let acc_rect = Rect::from_min_size(Pos2::new(cx, bar_rect.min.y), Vec2::new(accent_w, btn_h));
        let acc_tip = if has_layer && query_non_empty && !view.matches.is_empty() {
            "Apply selected match (Enter)"
        } else {
            "Close (Esc)"
        };
        if icon_button(ui, acc_rect, "ql-accent", acc_tip, false, |p, r, hov| {
            paint_accent_icon(p, r, hov);
        }) {
            if has_layer && query_non_empty && !view.matches.is_empty() {
                actions.push(UiAction::RunSelected);
            } else {
                actions.push(UiAction::Close);
            }
        }

        // ------------------------------------------------------------------ Warning Strip (No Layer / Disconnected)
        if !has_layer && !view.settings_open {
            let (warn_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
            ui.painter().rect_filled(warn_rect, 0.0, BG_WARN);
            ui.painter().line_segment(
                [warn_rect.left_top(), warn_rect.right_top()],
                Stroke::new(1.0_f32, Color32::from_rgb(45, 45, 48)),
            );
            let msg = if !view.selection.connected {
                if view.selection.hint.is_empty() {
                    "Not connected to EffectCraft."
                } else {
                    view.selection.hint.as_str()
                }
            } else if !view.selection.has_comp {
                "No active composition."
            } else {
                "No layer is selected."
            };
            ui.painter().text(
                Pos2::new(warn_rect.min.x + 12.0, warn_rect.center().y),
                Align2::LEFT_CENTER,
                msg,
                FontId::proportional(13.0),
                Color32::from_rgb(232, 234, 238),
            );
            return;
        }

        // ------------------------------------------------------------------ Results Dropdown (Only when typing)
        if has_layer && query_non_empty {
            let visible_rows = if view.settings_open {
                view.matches.len().min(5)
            } else {
                view.matches.len().min(MAX_VISIBLE_ROWS)
            };
            let list_h = 24.0 + (visible_rows.max(1) as f32) * ROW_HEIGHT + 8.0;
            let (list_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), list_h), Sense::hover());
            ui.painter().rect_filled(list_rect, 0.0, BG_LIST);
            ui.painter().line_segment(
                [list_rect.left_top(), list_rect.right_top()],
                Stroke::new(1.0_f32, Color32::from_rgb(52, 54, 60)),
            );

            // Section header ("• Effects")
            let header_y = list_rect.min.y + 13.0;
            ui.painter().circle_filled(Pos2::new(list_rect.min.x + 16.0, header_y), 3.2, ACCENT_BLUE);
            let sec_label = view
                .matches
                .first()
                .map(|m| m.kind.section_label())
                .unwrap_or("No matches");
            ui.painter().text(
                Pos2::new(list_rect.min.x + 28.0, header_y),
                Align2::LEFT_CENTER,
                sec_label,
                FontId::proportional(11.5),
                TEXT_MUTED,
            );

            if view.matches.is_empty() {
                ui.painter().text(
                    Pos2::new(list_rect.min.x + 28.0, list_rect.min.y + 38.0),
                    Align2::LEFT_CENTER,
                    "No matching effects, presets, or actions.",
                    FontId::proportional(13.0),
                    TEXT_MUTED,
                );
            } else {
                let mut row_y = list_rect.min.y + 24.0;
                for (idx, item) in view.matches.iter().take(visible_rows).enumerate() {
                    let r = Rect::from_min_size(Pos2::new(list_rect.min.x, row_y), Vec2::new(list_rect.width(), ROW_HEIGHT));
                    let resp = ui.interact(r, ui.id().with(("ql-row", idx)), Sense::click());
                    let is_sel = idx == *view.selected_idx;

                    if is_sel {
                        ui.painter().rect_filled(r, 0.0, ACCENT_BLUE);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(r, 0.0, Color32::from_rgb(44, 46, 52));
                    }

                    // Prefix badges (Favorite star + custom alias)
                    let mut x = r.min.x + 26.0;
                    if view.cfg.is_favorite(&item.key) {
                        ui.painter().text(
                            Pos2::new(r.min.x + 10.0, r.center().y),
                            Align2::LEFT_CENTER,
                            "★",
                            FontId::proportional(12.0),
                            if is_sel { Color32::WHITE } else { Color32::from_rgb(245, 196, 66) },
                        );
                    }
                    if let Some(alias) = view.cfg.aliases.get(&item.key) {
                        let tag = format!("[{alias}]");
                        let gal = ui.painter().layout_no_wrap(
                            tag,
                            FontId::monospace(11.0),
                            if is_sel { Color32::from_rgb(225, 240, 255) } else { ACCENT_CYAN },
                        );
                        let tw = gal.size().x;
                        ui.painter().galley(Pos2::new(x, r.center().y - gal.size().y * 0.5), gal, Color32::WHITE);
                        x += tw + 6.0;
                    }

                    // Main item name
                    ui.painter().text(
                        Pos2::new(x, r.center().y),
                        Align2::LEFT_CENTER,
                        &item.name,
                        FontId::proportional(13.5),
                        if is_sel { Color32::WHITE } else { Color32::from_rgb(232, 234, 240) },
                    );

                    // Subtle right-aligned badge/category
                    let right_text = match item.kind {
                        ItemKind::Effect => item.category.as_str(),
                        _ => item.kind.badge(),
                    };
                    if !right_text.is_empty() {
                        ui.painter().text(
                            Pos2::new(r.max.x - 10.0, r.center().y),
                            Align2::RIGHT_CENTER,
                            right_text,
                            FontId::proportional(11.0),
                            if is_sel { Color32::from_rgb(212, 232, 255) } else { TEXT_MUTED },
                        );
                    }

                    if resp.clicked() {
                        *view.selected_idx = idx;
                        if view.settings_open {
                            *view.alias_draft = view.cfg.aliases.get(&item.key).cloned().unwrap_or_default();
                        } else {
                            actions.push(UiAction::RunIndex(idx));
                        }
                    }

                    row_y += ROW_HEIGHT;
                }
            }
        }

        // ------------------------------------------------------------------ Settings / Manage Drawer
        if view.settings_open {
            let panel_frame = egui::Frame::NONE
                .fill(BG_SETTINGS)
                .inner_margin(egui::Margin::symmetric(10, 8));
            panel_frame.show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);

                // Connection status row
                ui.horizontal(|ui| {
                    let dot_col = if view.selection.connected {
                        Color32::from_rgb(64, 192, 87)
                    } else {
                        Color32::from_rgb(235, 90, 90)
                    };
                    let (dot_r, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(dot_r.center(), 4.0, dot_col);
                    ui.label(
                        egui::RichText::new(format!("Bridge: {}", view.selection.bridge.label()))
                            .size(12.0)
                            .color(ICON_BRIGHT),
                    );
                    if ui.small_button("Reconnect").clicked() {
                        actions.push(UiAction::Reconnect);
                    }
                });

                ui.separator();

                // Selected item Favorite + Alias row
                let active_item = view.matches.get(*view.selected_idx).copied();
                ui.horizontal(|ui| {
                    if let Some(item) = active_item {
                        let is_fav = view.cfg.is_favorite(&item.key);
                        if ui.button(if is_fav { "★ Unpin" } else { "☆ Pin" }).clicked() {
                            actions.push(UiAction::ToggleFavorite(item.key.clone()));
                        }
                        ui.label(egui::RichText::new("Alias:").size(12.0).color(TEXT_MUTED));
                        ui.add(egui::TextEdit::singleline(view.alias_draft).desired_width(72.0).hint_text("e.g. cc"));
                        if ui.button("Set").clicked() {
                            actions.push(UiAction::SetAlias(item.key.clone(), view.alias_draft.clone()));
                        }
                        if ui.button("Clear").clicked() {
                            actions.push(UiAction::ClearAlias(item.key.clone()));
                        }
                    } else {
                        ui.label(
                            egui::RichText::new("Type above to pick an effect/preset to pin or alias.")
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                    }
                });

                // User presets folder
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("User Presets:").size(12.0).color(TEXT_MUTED));
                    if ui.small_button("Browse...").clicked() {
                        actions.push(UiAction::PickPresetsFolder);
                    }
                    if ui.small_button("Clear").clicked() {
                        actions.push(UiAction::ClearPresetsFolder);
                    }
                    let dir_label = if view.cfg.user_presets_dir.is_empty() {
                        "(none)"
                    } else {
                        view.cfg.user_presets_dir.as_str()
                    };
                    ui.add(
                        egui::Label::new(egui::RichText::new(dir_label).size(11.0).color(TEXT_MUTED))
                            .truncate(),
                    );
                });

                // Hotkey & Launch at Startup
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Hotkey:").size(12.0).color(TEXT_MUTED));
                    egui::ComboBox::from_id_salt("ql-hotkey-combo")
                        .selected_text(view.cfg.hotkey.label())
                        .width(135.0)
                        .show_ui(ui, |ui| {
                            for preset in HotkeyPreset::all() {
                                if ui.selectable_label(view.cfg.hotkey == *preset, preset.label()).clicked() {
                                    actions.push(UiAction::ChangeHotkey(preset.clone()));
                                }
                            }
                        });
                    let mut startup = view.run_at_startup;
                    if ui.checkbox(&mut startup, "Start with Windows").changed() {
                        actions.push(UiAction::ToggleStartup(startup));
                    }
                });

                // Summary of active aliases
                if !view.cfg.aliases.is_empty() {
                    let preview: Vec<String> = view
                        .cfg
                        .aliases
                        .iter()
                        .take(6)
                        .map(|(k, v)| format!("{v}→{}", k.split(':').nth(1).unwrap_or(k)))
                        .collect();
                    ui.label(
                        egui::RichText::new(format!("Aliases: {}", preview.join("  ")))
                            .size(11.0)
                            .color(TEXT_MUTED),
                    );
                }
            });
        }

        // ------------------------------------------------------------------ Status strip (errors / notices)
        if !view.status_msg.is_empty() {
            let (sr, _) = ui.allocate_exact_size(Vec2::new(card_w - 2.0, 26.0), Sense::hover());
            ui.painter().rect_filled(sr, 0.0, Color32::from_rgb(38, 40, 46));
            ui.painter().text(
                Pos2::new(sr.min.x + 10.0, sr.center().y),
                Align2::LEFT_CENTER,
                view.status_msg,
                FontId::proportional(11.5),
                Color32::from_rgb(230, 232, 238),
            );
        }
                    });
                });
            actual_card_h = card_resp.response.rect.height();
        });

    (actions, Vec2::new(card_w, actual_card_h))
}

fn icon_button(
    ui: &mut egui::Ui,
    rect: Rect,
    id: &str,
    tooltip: &str,
    active: bool,
    paint: impl FnOnce(&egui::Painter, Rect, bool),
) -> bool {
    let resp = ui.interact(rect, ui.id().with(id), Sense::click());
    let hovered = resp.hovered();
    if active {
        ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(38, 42, 50));
    } else if hovered {
        ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(32, 34, 40));
    }
    paint(ui.painter(), rect, hovered || active);
    let clicked = resp.clicked();
    let _ = resp.on_hover_text(tooltip);
    clicked
}

fn paint_search_icon(p: &egui::Painter, r: Rect) {
    let c = r.center() - Vec2::new(2.0, 2.0);
    let radius = 6.5;
    p.circle_stroke(c, radius, Stroke::new(2.0_f32, ICON_BRIGHT));
    p.line_segment(
        [c + Vec2::new(4.8, 4.8), c + Vec2::new(9.8, 9.8)],
        Stroke::new(2.2_f32, ICON_BRIGHT),
    );
}

fn paint_camera_icon(p: &egui::Painter, r: Rect, bright: bool) {
    let col = if bright { ICON_BRIGHT } else { ICON_DIM };
    let c = r.center();
    let body = Rect::from_center_size(c + Vec2::new(0.0, 1.5), Vec2::new(17.0, 11.5));
    p.rect_filled(body, 2.0, col);
    let hump = Rect::from_center_size(c + Vec2::new(0.0, -5.0), Vec2::new(7.0, 3.0));
    p.rect_filled(hump, 1.0, col);
    p.circle_filled(body.center(), 3.6, BG_BAR);
    p.circle_filled(body.center(), 1.6, col);
}

fn paint_image_icon(p: &egui::Painter, r: Rect, bright: bool) {
    let col = if bright { ICON_BRIGHT } else { ICON_DIM };
    let c = r.center();
    let frame = Rect::from_center_size(c, Vec2::new(17.0, 13.0));
    p.rect_stroke(frame, 1.5, Stroke::new(1.6_f32, col), StrokeKind::Inside);
    // Left divider + mountain peaks (matching reference icon)
    p.line_segment(
        [Pos2::new(frame.min.x + 4.5, frame.min.y), Pos2::new(frame.min.x + 4.5, frame.max.y)],
        Stroke::new(1.3_f32, col),
    );
    p.line_segment(
        [Pos2::new(frame.min.x + 6.5, frame.max.y - 2.5), Pos2::new(frame.min.x + 10.0, frame.center().y - 1.0)],
        Stroke::new(1.6_f32, col),
    );
    p.line_segment(
        [Pos2::new(frame.min.x + 10.0, frame.center().y - 1.0), Pos2::new(frame.max.x - 2.5, frame.max.y - 2.5)],
        Stroke::new(1.6_f32, col),
    );
    p.circle_filled(Pos2::new(frame.max.x - 4.5, frame.min.y + 4.0), 1.3, col);
}

fn paint_save_icon(p: &egui::Painter, r: Rect, bright: bool) {
    let col = if bright { ICON_BRIGHT } else { ICON_DIM };
    let c = r.center();
    let st = Stroke::new(1.9_f32, col);
    p.line_segment([c + Vec2::new(0.0, -7.5), c + Vec2::new(0.0, 2.0)], st);
    p.line_segment([c + Vec2::new(-4.5, -1.5), c + Vec2::new(0.0, 2.5)], st);
    p.line_segment([c + Vec2::new(4.5, -1.5), c + Vec2::new(0.0, 2.5)], st);
    p.line_segment([c + Vec2::new(-7.5, 3.0), c + Vec2::new(-7.5, 6.5)], st);
    p.line_segment([c + Vec2::new(-7.5, 6.5), c + Vec2::new(7.5, 6.5)], st);
    p.line_segment([c + Vec2::new(7.5, 6.5), c + Vec2::new(7.5, 3.0)], st);
}

fn paint_gear_icon(p: &egui::Painter, r: Rect, bright: bool) {
    let col = if bright { ICON_BRIGHT } else { ICON_DIM };
    let c = r.center();
    for i in 0..8 {
        let a = (i as f32) * std::f32::consts::FRAC_PI_4;
        let dir = Vec2::new(a.cos(), a.sin());
        p.line_segment([c + dir * 4.5, c + dir * 8.2], Stroke::new(2.8_f32, col));
    }
    p.circle_filled(c, 5.2, col);
    p.circle_filled(c, 2.4, BG_BAR);
}

fn paint_accent_icon(p: &egui::Painter, r: Rect, bright: bool) {
    let col = if bright { Color32::from_rgb(90, 200, 255) } else { ACCENT_CYAN };
    let c = r.center();
    let pts = vec![
        c + Vec2::new(-5.5, -7.5),
        c + Vec2::new(7.5, 0.0),
        c + Vec2::new(-5.5, 7.5),
    ];
    p.add(egui::Shape::closed_line(pts, Stroke::new(2.0_f32, col)));
    p.circle_filled(c + Vec2::new(-1.0, 0.0), 2.0, col);
}
