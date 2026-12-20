#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod catalog;
mod state;
mod ui;
mod win_hook;

use bridge::{EditorSelectionState, execute_engine_command, fetch_catalog, query_selection_state};
use catalog::{CatalogItem, ItemKind, builtin_actions, scan_user_presets, search_catalog};
use eframe::egui;
use serde_json::json;
use state::AppConfig;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use ui::{UiAction, UiViewState, desired_window_size, render_overlay};
use win_hook::{
    AppSignal, TriggerEvent, WorkArea, clamp_popup_pos, find_window_by_title, force_focus_overlay,
    force_hide_window, is_run_at_startup_enabled, make_tray_icon_rgba, preset_to_u8,
    query_cursor_and_work_area, restore_foreground_window, set_run_at_startup, spawn_hotkey_thread,
};

const WINDOW_TITLE: &str = "EffectCraft Quick Launcher";

struct QuickLauncherApp {
    rx: Receiver<AppSignal>,
    hotkey_slot: Arc<AtomicU8>,
    overlay_visible: Arc<AtomicBool>,
    shutdown: Arc<AtomicBool>,
    _tray: Option<TrayIcon>,
    tray_show_id: tray_icon::menu::MenuId,
    tray_settings_id: tray_icon::menu::MenuId,
    tray_quit_id: tray_icon::menu::MenuId,

    cfg: AppConfig,
    catalog: Vec<CatalogItem>,
    selection: EditorSelectionState,

    visible: bool,
    startup_hide_frames: u8,
    self_hwnd: isize,
    shown_at: Instant,
    focus_frames_left: u8,
    saved_ec_hwnd: isize,
    modal_dialog_open: bool,

    query: String,
    selected_idx: usize,
    settings_open: bool,
    alias_draft: String,
    status_msg: String,
    run_at_startup: bool,
    last_size: egui::Vec2,
    anchor_cursor: (i32, i32),
    anchor_area: WorkArea,
}

impl QuickLauncherApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        rx: Receiver<AppSignal>,
        tx: mpsc::Sender<AppSignal>,
        hotkey_slot: Arc<AtomicU8>,
        overlay_visible: Arc<AtomicBool>,
        shutdown: Arc<AtomicBool>,
    ) -> Self {
        let cfg = AppConfig::load();
        hotkey_slot.store(preset_to_u8(&cfg.hotkey), Ordering::Relaxed);

        let egui_ctx = cc.egui_ctx.clone();
        spawn_hotkey_thread(
            tx,
            Arc::clone(&hotkey_slot),
            Arc::clone(&overlay_visible),
            Arc::clone(&shutdown),
            Arc::new(move || egui_ctx.request_repaint()),
        );

        let menu = Menu::new();
        let show_item = MenuItem::new("Show Quick Launcher", true, None);
        let settings_item = MenuItem::new("Settings...", true, None);
        let quit_item = MenuItem::new("Quit Quick Launcher", true, None);
        let _ = menu.append(&show_item);
        let _ = menu.append(&settings_item);
        let _ = menu.append(&quit_item);

        let (rgba, w, h) = make_tray_icon_rgba();
        let tray = Icon::from_rgba(rgba, w, h).ok().and_then(|icon| {
            TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("EffectCraft Quick Launcher (Ctrl+Space)")
                .with_icon(icon)
                .build()
                .ok()
        });

        let mut app = Self {
            rx,
            hotkey_slot,
            overlay_visible,
            shutdown,
            _tray: tray,
            tray_show_id: show_item.id().clone(),
            tray_settings_id: settings_item.id().clone(),
            tray_quit_id: quit_item.id().clone(),
            cfg,
            catalog: Vec::new(),
            selection: EditorSelectionState::default(),
            visible: false,
            startup_hide_frames: 6,
            self_hwnd: 0,
            shown_at: Instant::now(),
            focus_frames_left: 0,
            saved_ec_hwnd: 0,
            modal_dialog_open: false,
            query: String::new(),
            selected_idx: 0,
            settings_open: false,
            alias_draft: String::new(),
            status_msg: String::new(),
            run_at_startup: is_run_at_startup_enabled(),
            last_size: egui::Vec2::new(ui::COMPACT_WIDTH, ui::BAR_HEIGHT),
            anchor_cursor: (400, 300),
            anchor_area: WorkArea { left: 0, top: 0, right: 1920, bottom: 1040 },
        };
        app.refresh_catalog();
        app
    }

    fn refresh_catalog(&mut self) {
        match fetch_catalog(&self.cfg) {
            Ok((_kind, items)) => {
                self.catalog = items;
            }
            Err(_) => {
                let mut fallback = scan_user_presets(&self.cfg.user_presets_dir);
                fallback.extend(builtin_actions());
                self.catalog = fallback;
            }
        }
    }

    fn show_overlay(&mut self, ctx: &egui::Context, ev: TriggerEvent, open_settings: bool) {
        self.saved_ec_hwnd = ev.ec_hwnd;
        self.anchor_cursor = (ev.cursor_x, ev.cursor_y);
        self.anchor_area = ev.work_area;
        self.query.clear();
        self.selected_idx = 0;
        self.alias_draft.clear();
        self.status_msg.clear();
        self.settings_open = open_settings;

        self.selection = query_selection_state();
        if self.selection.connected && self.catalog.len() <= 20 {
            self.refresh_catalog();
        }

        let has_layer = self.selection.connected && self.selection.has_comp && self.selection.selected_layers > 0;
        let size = desired_window_size(
            has_layer,
            self.selection.connected,
            true,
            0,
            self.settings_open,
            false,
        );
        self.last_size = size;

        let ppp = ctx.pixels_per_point().max(1.0);
        let (phys_x, phys_y) = clamp_popup_pos(
            ev.cursor_x,
            ev.cursor_y,
            (size.x * ppp).round() as i32,
            (size.y * ppp).round() as i32,
            ev.work_area,
        );

        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
            phys_x as f32 / ppp,
            phys_y as f32 / ppp,
        )));
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        if self.self_hwnd == 0 {
            self.self_hwnd = find_window_by_title(WINDOW_TITLE);
        }
        force_focus_overlay(self.self_hwnd, ev.ec_hwnd);

        self.visible = true;
        self.startup_hide_frames = 0;
        self.overlay_visible.store(true, Ordering::Relaxed);
        self.shown_at = Instant::now();
        self.focus_frames_left = 4;
    }

    fn hide_overlay(&mut self, ctx: &egui::Context, restore_focus: bool) {
        if !self.visible {
            return;
        }
        self.visible = false;
        self.overlay_visible.store(false, Ordering::Relaxed);
        self.settings_open = false;
        self.query.clear();
        self.status_msg.clear();
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        if self.self_hwnd == 0 {
            self.self_hwnd = find_window_by_title(WINDOW_TITLE);
        }
        force_hide_window(self.self_hwnd);
        if restore_focus && self.saved_ec_hwnd != 0 {
            restore_foreground_window(self.saved_ec_hwnd);
        }
    }

    fn execute_item(&mut self, ctx: &egui::Context, item: &CatalogItem) {
        let key = item.key.clone();
        let res = match item.kind {
            ItemKind::Effect => execute_engine_command(
                "effect.apply",
                json!({"effect": item.target}),
                Some(&format!("Apply {}", item.name)),
            ),
            ItemKind::BuiltinPreset => execute_engine_command(
                "anim.applyBuiltinPreset",
                json!({"preset": item.target}),
                Some(&format!("Apply {}", item.name)),
            ),
            ItemKind::UserPreset => execute_engine_command(
                "anim.applyPreset",
                json!({"path": item.target}),
                Some(&format!("Apply {}", item.name)),
            ),
            ItemKind::Action => match item.target.as_str() {
                "__copyFrame__" => {
                    self.run_copy_frame(ctx);
                    return;
                }
                "__savePng__" => {
                    self.run_save_png(ctx);
                    return;
                }
                "__savePreset__" => {
                    self.run_save_preset(ctx);
                    return;
                }
                "__newNull__" => execute_engine_command("layer.newNull", json!({}), Some("New Null")),
                "__newAdjustment__" => execute_engine_command("layer.newAdjustment", json!({}), Some("New Adjustment")),
                "__newSolid__" => execute_engine_command("layer.newSolid", json!({}), Some("New Solid")),
                "__newText__" => execute_engine_command("layer.newText", json!({"text": "Text"}), Some("New Text")),
                "__newShape__" => execute_engine_command("layer.newShape", json!({"kind": "rect"}), Some("New Shape")),
                "__precompose__" => execute_engine_command("layer.precompose", json!({}), Some("Pre-compose")),
                "__centerAnchor__" => execute_engine_command("layer.centerAnchor", json!({}), Some("Center Anchor")),
                "__centerLayer__" => execute_engine_command("layer.transform", json!({"op": "center"}), Some("Center Layer")),
                "__fitComp__" => execute_engine_command("layer.transform", json!({"op": "fit"}), Some("Fit to Comp")),
                "__resetTransform__" => execute_engine_command("layer.transform", json!({"op": "reset"}), Some("Reset Transform")),
                "__duplicate__" => execute_engine_command("edit.duplicate", json!({}), Some("Duplicate")),
                "__splitLayer__" => execute_engine_command("edit.splitLayer", json!({}), Some("Split Layer")),
                "__purge__" => execute_engine_command("edit.purge", json!({"what": "all", "wait": true}), None),
                other => Err(format!("Unknown action: {other}")),
            },
        };

        match res {
            Ok(_) => {
                self.cfg.record_recent(&key);
                let _ = self.cfg.save();
                self.hide_overlay(ctx, true);
            }
            Err(e) => {
                self.status_msg = e;
            }
        }
    }

    fn run_copy_frame(&mut self, ctx: &egui::Context) {
        match execute_engine_command("comp.copyFrame", json!({}), None) {
            Ok(_) => self.hide_overlay(ctx, true),
            Err(e) => self.status_msg = format!("Copy Frame: {e}"),
        }
    }

    fn run_save_png(&mut self, ctx: &egui::Context) {
        self.modal_dialog_open = true;
        let picked = rfd::FileDialog::new()
            .set_title("Save Current Frame as PNG")
            .add_filter("PNG Image", &["png"])
            .set_file_name("frame.png")
            .save_file();
        self.modal_dialog_open = false;
        self.shown_at = Instant::now();

        let Some(mut path) = picked else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("png");
        }
        match execute_engine_command("comp.saveFrameAs", json!({"path": path.to_string_lossy()}), None) {
            Ok(_) => self.hide_overlay(ctx, true),
            Err(e) => self.status_msg = format!("Save PNG: {e}"),
        }
    }

    fn run_save_preset(&mut self, ctx: &egui::Context) {
        self.modal_dialog_open = true;
        let mut dlg = rfd::FileDialog::new()
            .set_title("Save Selected Properties/Effects as Preset")
            .add_filter("EffectCraft Preset", &["ecpreset"])
            .set_file_name("My Preset.ecpreset");
        if !self.cfg.user_presets_dir.is_empty() {
            dlg = dlg.set_directory(&self.cfg.user_presets_dir);
        }
        let picked = dlg.save_file();
        self.modal_dialog_open = false;
        self.shown_at = Instant::now();

        let Some(mut path) = picked else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("ecpreset");
        }
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Custom Preset".into());
        match execute_engine_command(
            "anim.savePreset",
            json!({"path": path.to_string_lossy(), "name": name}),
            None,
        ) {
            Ok(_) => {
                self.refresh_catalog();
                self.hide_overlay(ctx, true);
            }
            Err(e) => self.status_msg = format!("Save Preset: {e}"),
        }
    }

    fn poll_signals(&mut self, ctx: &egui::Context) {
        while let Ok(sig) = self.rx.try_recv() {
            match sig {
                AppSignal::ShowAtCursor(ev) => {
                    if self.visible {
                        self.hide_overlay(ctx, true);
                    } else {
                        self.show_overlay(ctx, ev, false);
                    }
                }
            }
        }

        // Poll left-click on tray icon to toggle Quick Launcher cleanly
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                if self.visible {
                    self.hide_overlay(ctx, true);
                } else {
                    let (cx, cy, area) = query_cursor_and_work_area();
                    self.show_overlay(
                        ctx,
                        TriggerEvent {
                            ec_hwnd: self.saved_ec_hwnd,
                            cursor_x: cx,
                            cursor_y: cy,
                            work_area: area,
                        },
                        false,
                    );
                }
            }
        }

        // Poll tray context menu events
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == self.tray_show_id {
                let (cx, cy, area) = query_cursor_and_work_area();
                self.show_overlay(
                    ctx,
                    TriggerEvent {
                        ec_hwnd: self.saved_ec_hwnd,
                        cursor_x: cx,
                        cursor_y: cy,
                        work_area: area,
                    },
                    false,
                );
            } else if ev.id == self.tray_settings_id {
                let (cx, cy, area) = query_cursor_and_work_area();
                self.show_overlay(
                    ctx,
                    TriggerEvent {
                        ec_hwnd: self.saved_ec_hwnd,
                        cursor_x: cx,
                        cursor_y: cy,
                        work_area: area,
                    },
                    true,
                );
            } else if ev.id == self.tray_quit_id {
                self.shutdown.store(true, Ordering::Relaxed);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

impl eframe::App for QuickLauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_signals(ctx);

        // Keep light periodic wakeup so tray menu clicks work promptly even while hidden.
        ctx.request_repaint_after(Duration::from_millis(if self.visible { 16 } else { 100 }));

        if !self.visible {
            // eframe 0.31 calls window.set_visible(true) after painting the first frame even
            // when ViewportBuilder::with_visible(false) is set. Actively enforce SW_HIDE during
            // startup frames so the overlay never flashes or leaves a black bar on screen.
            if self.startup_hide_frames > 0 {
                self.startup_hide_frames -= 1;
                if self.self_hwnd == 0 {
                    self.self_hwnd = find_window_by_title(WINDOW_TITLE);
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                force_hide_window(self.self_hwnd);
                ctx.request_repaint_after(Duration::from_millis(20));
            }
            return;
        }

        // Click outside to auto-close (after short focus-handoff grace window).
        let focused = ctx.input(|i| i.viewport().focused);
        if !self.modal_dialog_open
            && self.shown_at.elapsed() > Duration::from_millis(260)
            && focused == Some(false)
        {
            self.hide_overlay(ctx, false);
            return;
        }

        let has_layer = self.selection.connected && self.selection.has_comp && self.selection.selected_layers > 0;
        let matches: Vec<&CatalogItem> = if has_layer && !self.query.trim().is_empty() {
            search_catalog(&self.catalog, &self.query, &self.cfg, 12)
        } else {
            Vec::new()
        };

        if self.selected_idx >= matches.len() && !matches.is_empty() {
            self.selected_idx = matches.len() - 1;
        }

        // Dynamically fit window height to collapsed/expanded state.
        let want_size = desired_window_size(
            has_layer,
            self.selection.connected,
            self.query.trim().is_empty(),
            matches.len(),
            self.settings_open,
            !self.status_msg.is_empty(),
        );
        if (want_size - self.last_size).length() > 0.5 {
            self.last_size = want_size;
            let ppp = ctx.pixels_per_point().max(1.0);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(want_size));
            // Re-clamp vertically if expansion would cross the bottom of the monitor.
            let (px, py) = clamp_popup_pos(
                self.anchor_cursor.0,
                self.anchor_cursor.1,
                (want_size.x * ppp).round() as i32,
                (want_size.y * ppp).round() as i32,
                self.anchor_area,
            );
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                px as f32 / ppp,
                py as f32 / ppp,
            )));
        }

        let req_focus = self.focus_frames_left > 0;
        if self.focus_frames_left > 0 {
            self.focus_frames_left -= 1;
        }

        let mut view = UiViewState {
            selection: &self.selection,
            query: &mut self.query,
            matches: &matches,
            selected_idx: &mut self.selected_idx,
            settings_open: self.settings_open,
            cfg: &self.cfg,
            alias_draft: &mut self.alias_draft,
            status_msg: &self.status_msg,
            request_search_focus: req_focus,
            run_at_startup: self.run_at_startup,
        };
        let actions = render_overlay(ctx, &mut view);
        let chosen_item = matches.get(self.selected_idx).cloned().cloned();
        let all_matched: Vec<CatalogItem> = matches.into_iter().cloned().collect();

        for act in actions {
            match act {
                UiAction::Close => self.hide_overlay(ctx, true),
                UiAction::RunSelected => {
                    if let Some(item) = &chosen_item {
                        self.execute_item(ctx, item);
                    }
                }
                UiAction::RunIndex(idx) => {
                    if let Some(item) = all_matched.get(idx) {
                        self.execute_item(ctx, item);
                    }
                }
                UiAction::CopyFrame => self.run_copy_frame(ctx),
                UiAction::SavePng => self.run_save_png(ctx),
                UiAction::SavePreset => self.run_save_preset(ctx),
                UiAction::ToggleSettings => {
                    self.settings_open = !self.settings_open;
                    self.status_msg.clear();
                    if self.settings_open
                        && let Some(item) = &chosen_item
                    {
                        self.alias_draft = self.cfg.aliases.get(&item.key).cloned().unwrap_or_default();
                    }
                }
                UiAction::ToggleFavorite(key) => {
                    let pinned = self.cfg.toggle_favorite(&key);
                    let _ = self.cfg.save();
                    self.status_msg = if pinned { "Pinned to favorites.".into() } else { "Removed from favorites.".into() };
                }
                UiAction::SetAlias(key, raw) => {
                    let replaced = self.cfg.set_alias(&key, &raw);
                    let _ = self.cfg.save();
                    self.status_msg = if raw.trim().is_empty() {
                        "Cleared alias.".into()
                    } else if replaced.is_some() {
                        format!("Bound alias '{}' (replaced previous).", raw.trim().to_ascii_lowercase())
                    } else {
                        format!("Bound alias '{}'.", raw.trim().to_ascii_lowercase())
                    };
                }
                UiAction::ClearAlias(key) => {
                    self.cfg.set_alias(&key, "");
                    self.alias_draft.clear();
                    let _ = self.cfg.save();
                    self.status_msg = "Cleared alias.".into();
                }
                UiAction::PickPresetsFolder => {
                    self.modal_dialog_open = true;
                    let picked = rfd::FileDialog::new()
                        .set_title("Select User Presets (.ecpreset) Folder")
                        .pick_folder();
                    self.modal_dialog_open = false;
                    self.shown_at = Instant::now();
                    if let Some(dir) = picked {
                        self.cfg.user_presets_dir = dir.to_string_lossy().to_string();
                        let _ = self.cfg.save();
                        self.refresh_catalog();
                        self.status_msg = "Updated User Presets folder.".into();
                    }
                }
                UiAction::ClearPresetsFolder => {
                    self.cfg.user_presets_dir.clear();
                    let _ = self.cfg.save();
                    self.refresh_catalog();
                    self.status_msg = "Cleared User Presets folder.".into();
                }
                UiAction::ChangeHotkey(preset) => {
                    self.hotkey_slot.store(preset_to_u8(&preset), Ordering::Relaxed);
                    self.cfg.hotkey = preset.clone();
                    let _ = self.cfg.save();
                    self.status_msg = format!("Hotkey set to {}.", preset.label());
                }
                UiAction::ToggleStartup(enable) => {
                    let exe = std::env::current_exe()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_default();
                    match set_run_at_startup(enable, &exe) {
                        Ok(()) => {
                            self.run_at_startup = enable;
                            self.status_msg = if enable {
                                "Enabled start with Windows.".into()
                            } else {
                                "Disabled start with Windows.".into()
                            };
                        }
                        Err(e) => self.status_msg = e,
                    }
                }
                UiAction::Reconnect => {
                    self.selection = query_selection_state();
                    self.refresh_catalog();
                    self.status_msg = if self.selection.connected {
                        format!("Connected via {}.", self.selection.bridge.label())
                    } else {
                        self.selection.hint.clone()
                    };
                }
            }
        }
    }
}

fn main() -> eframe::Result {
    let (tx, rx) = mpsc::channel::<AppSignal>();
    let hotkey_slot = Arc::new(AtomicU8::new(0));
    let overlay_visible = Arc::new(AtomicBool::new(false));
    let shutdown = Arc::new(AtomicBool::new(false));

    let viewport = egui::ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_position([-32000.0, -32000.0])
        .with_inner_size([ui::COMPACT_WIDTH, ui::BAR_HEIGHT])
        .with_decorations(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false)
        .with_visible(false);

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(move |cc| {
            Ok(Box::new(QuickLauncherApp::new(
                cc,
                rx,
                tx,
                hotkey_slot,
                overlay_visible,
                shutdown,
            )))
        }),
    )
}
