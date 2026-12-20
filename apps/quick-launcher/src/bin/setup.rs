#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const APP_DISPLAY_NAME: &str = "EffectCraft Quick Launcher";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const BRIDGE_FILENAME: &str = "Quick Launcher Bridge.jsx";
const HELPER_EXE_NAME: &str = "effectcraft-helper-quick-launcher.exe";
const BRIDGE_SOURCE: &str = include_str!("../../bridge/Quick Launcher Bridge.jsx");

#[cfg(feature = "embed-payload")]
const APP_PAYLOAD: &[u8] = include_bytes!(env!("QL_PAYLOAD_EXE"));

#[cfg(not(feature = "embed-payload"))]
const APP_PAYLOAD: &[u8] = b"";

#[derive(Clone, Debug)]
struct InstallOptions {
    uninstall_dir: PathBuf,
    ec_config_dir: PathBuf,
    enable_ec_scripting_net: bool,
    start_if_ec_open: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        let local_app = std::env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."));
        let appdata = std::env::var("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."));
        let ec_cfg = std::env::var("EFFECTCRAFT_CONFIG_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| appdata.join("EffectCraft"));

        Self {
            uninstall_dir: local_app.join("Programs").join(APP_DISPLAY_NAME),
            ec_config_dir: ec_cfg,
            enable_ec_scripting_net: true,
            start_if_ec_open: true,
        }
    }
}

fn stop_running_launcher() {
    for exe in ["quick-launcher.exe", HELPER_EXE_NAME] {
        let _ = Command::new("taskkill")
            .args(["/IM", exe, "/F"])
            .output();
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
}

fn is_effectcraft_running() -> bool {
    Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq effectcraft.exe"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("effectcraft.exe"))
        .unwrap_or(false)
}

fn enable_allow_scripts_in_prefs(ec_config_dir: &Path) -> Result<bool, String> {
    let prefs_path = ec_config_dir.join("prefs.json");
    if !prefs_path.exists() {
        return Ok(false);
    }
    let bytes = fs::read(&prefs_path).map_err(|e| format!("Failed reading prefs.json: {e}"))?;
    let mut doc: Value = serde_json::from_slice(&bytes).map_err(|e| format!("Invalid prefs.json: {e}"))?;
    let already = doc
        .get("scripting")
        .and_then(|s| s.get("allowScriptsWriteFiles"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if already {
        return Ok(false);
    }
    if !doc.is_object() {
        return Ok(false);
    }
    let root = doc.as_object_mut().ok_or("prefs.json root is not an object")?;
    let scripting = root
        .entry("scripting")
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    if let Some(obj) = scripting.as_object_mut() {
        obj.insert("allowScriptsWriteFiles".into(), Value::Bool(true));
    }
    let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    fs::write(&prefs_path, text).map_err(|e| format!("Failed writing prefs.json: {e}"))?;
    Ok(true)
}

fn set_reg_sz(subkey: &str, name: &str, value: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RegCloseKey, RegCreateKeyW, RegSetValueExW,
    };
    let sk: Vec<u16> = format!("{subkey}\0").encode_utf16().collect();
    let vn: Vec<u16> = format!("{name}\0").encode_utf16().collect();
    let val: Vec<u16> = format!("{value}\0").encode_utf16().collect();
    unsafe {
        let mut hkey = std::ptr::null_mut();
        let rc = RegCreateKeyW(HKEY_CURRENT_USER, sk.as_ptr(), &mut hkey);
        if rc != 0 {
            return Err(format!("Registry create failed ({rc}) for {subkey}"));
        }
        let s = RegSetValueExW(
            hkey,
            vn.as_ptr(),
            0,
            REG_SZ,
            val.as_ptr() as *const u8,
            (val.len() * 2) as u32,
        );
        RegCloseKey(hkey);
        if s != 0 {
            return Err(format!("Registry write failed ({s}) for {name}"));
        }
    }
    Ok(())
}

fn delete_reg_value(subkey: &str, name: &str) {
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    };
    let sk: Vec<u16> = format!("{subkey}\0").encode_utf16().collect();
    let vn: Vec<u16> = format!("{name}\0").encode_utf16().collect();
    unsafe {
        let mut hkey = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, sk.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) == 0 {
            let _ = RegDeleteValueW(hkey, vn.as_ptr());
            RegCloseKey(hkey);
        }
    }
}

fn delete_reg_tree(subkey: &str) {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};
    let sk: Vec<u16> = format!("{subkey}\0").encode_utf16().collect();
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, sk.as_ptr());
    }
}

fn start_menu_lnk_path() -> Option<PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    Some(
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join(format!("{APP_DISPLAY_NAME}.lnk")),
    )
}

fn perform_install(opts: &InstallOptions) -> Result<Vec<String>, String> {
    if APP_PAYLOAD.is_empty() {
        return Err("Installer was built without embedded payload (rebuild with --features embed-payload).".into());
    }
    let mut notes = Vec::new();
    stop_running_launcher();

    // 1. Install helper binary directly into %APPDATA%\EffectCraft\helpers\ so EffectCraft
    //    auto-launches it on startup and shuts it down cleanly when EffectCraft closes.
    let helpers_dir = opts.ec_config_dir.join("helpers");
    fs::create_dir_all(&helpers_dir)
        .map_err(|e| format!("Failed creating EffectCraft helpers folder: {e}"))?;
    let helper_exe = helpers_dir.join(HELPER_EXE_NAME);
    fs::write(&helper_exe, APP_PAYLOAD)
        .map_err(|e| format!("Failed writing {HELPER_EXE_NAME}: {e}"))?;
    notes.push(format!("Installed EffectCraft background helper at {}", helper_exe.display()));

    // 2. Keep uninstaller copy for Windows Add/Remove Programs.
    fs::create_dir_all(&opts.uninstall_dir)
        .map_err(|e| format!("Failed creating uninstaller directory: {e}"))?;
    let uninstaller_exe = opts.uninstall_dir.join("Uninstall-QuickLauncher.exe");
    if let Ok(self_exe) = std::env::current_exe()
        && self_exe != uninstaller_exe
    {
        let _ = fs::copy(&self_exe, &uninstaller_exe);
    }

    // 3. Clean up any legacy tray/startup artifacts from older Quick Launcher installs.
    delete_reg_value("Software\\Microsoft\\Windows\\CurrentVersion\\Run", "EffectCraftQuickLauncher");
    let legacy_exe = opts.uninstall_dir.join("quick-launcher.exe");
    if legacy_exe.exists() {
        let _ = fs::remove_file(&legacy_exe);
    }
    if let Some(lnk) = start_menu_lnk_path()
        && lnk.exists()
    {
        let _ = fs::remove_file(&lnk);
    }
    let legacy_script = opts.ec_config_dir.join("Scripts").join("Quick Launcher.jsx");
    if legacy_script.exists() {
        let _ = fs::remove_file(&legacy_script);
    }

    // 4. Install Startup Bridge into %APPDATA%\EffectCraft\Scripts\Startup\
    let startup_dir = opts.ec_config_dir.join("Scripts").join("Startup");
    fs::create_dir_all(&startup_dir)
        .map_err(|e| format!("Failed creating EffectCraft Startup scripts folder: {e}"))?;
    let bridge_path = startup_dir.join(BRIDGE_FILENAME);
    fs::write(&bridge_path, BRIDGE_SOURCE)
        .map_err(|e| format!("Failed writing Startup bridge script: {e}"))?;
    notes.push(format!("Installed Startup bridge at {}", bridge_path.display()));

    let ec_running = is_effectcraft_running();
    if opts.enable_ec_scripting_net {
        if ec_running {
            notes.push(
                "EffectCraft is currently open: ensure Settings > Scripting & Expressions > Allow Scripts to Write Files and Access Network is enabled, then restart EffectCraft once.".into(),
            );
        } else {
            match enable_allow_scripts_in_prefs(&opts.ec_config_dir) {
                Ok(true) => notes.push("Enabled Allow Scripts to Write Files in EffectCraft prefs.json.".into()),
                Ok(false) => notes.push("EffectCraft scripting permission already enabled (or prefs.json not yet created).".into()),
                Err(e) => notes.push(format!("Could not update prefs.json ({e}) — enable it manually in EffectCraft Settings.")),
            }
        }
    }

    // 5. Register Windows Add/Remove Programs uninstaller.
    let uninst_key = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\EffectCraftQuickLauncher";
    let _ = set_reg_sz(uninst_key, "DisplayName", APP_DISPLAY_NAME);
    let _ = set_reg_sz(uninst_key, "DisplayVersion", APP_VERSION);
    let _ = set_reg_sz(uninst_key, "Publisher", "Rik-rut");
    let _ = set_reg_sz(uninst_key, "InstallLocation", &helpers_dir.to_string_lossy());
    let _ = set_reg_sz(
        uninst_key,
        "UninstallString",
        &format!("\"{}\" --uninstall", uninstaller_exe.display()),
    );

    if opts.start_if_ec_open && ec_running {
        let _ = Command::new(&helper_exe).spawn();
        notes.push("EffectCraft is open — started Quick Launcher silently for this session (it will auto-close when EffectCraft closes).".into());
    } else {
        notes.push("Ready! Quick Launcher will auto-start silently whenever you open EffectCraft and close automatically when EffectCraft exits.".into());
    }

    Ok(notes)
}

fn perform_uninstall(opts: &InstallOptions) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    stop_running_launcher();

    let helper_exe = opts.ec_config_dir.join("helpers").join(HELPER_EXE_NAME);
    if helper_exe.exists() {
        let _ = fs::remove_file(&helper_exe);
        notes.push(format!("Removed {}", helper_exe.display()));
    }

    let bridge_path = opts.ec_config_dir.join("Scripts").join("Startup").join(BRIDGE_FILENAME);
    if bridge_path.exists() {
        let _ = fs::remove_file(&bridge_path);
        notes.push(format!("Removed {}", bridge_path.display()));
    }

    delete_reg_value("Software\\Microsoft\\Windows\\CurrentVersion\\Run", "EffectCraftQuickLauncher");
    delete_reg_tree("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\EffectCraftQuickLauncher");
    notes.push("Removed registry entries.".into());

    if let Some(lnk) = start_menu_lnk_path()
        && lnk.exists()
    {
        let _ = fs::remove_file(&lnk);
        notes.push("Removed legacy Start Menu shortcut.".into());
    }

    let legacy_exe = opts.uninstall_dir.join("quick-launcher.exe");
    if legacy_exe.exists() {
        let _ = fs::remove_file(&legacy_exe);
        notes.push(format!("Removed {}", legacy_exe.display()));
    }

    Ok(notes)
}

struct SetupGui {
    opts: InstallOptions,
    uninstall_mode: bool,
    finished: bool,
    error: Option<String>,
    log: Vec<String>,
}

impl eframe::App for SetupGui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let panel_frame = egui::Frame::NONE
            .fill(egui::Color32::from_rgb(22, 23, 27))
            .inner_margin(egui::Margin::same(18));

        egui::CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 10.0);

            ui.heading(
                egui::RichText::new(format!("{APP_DISPLAY_NAME} Setup  v{APP_VERSION}"))
                    .size(19.0)
                    .color(egui::Color32::WHITE),
            );
            ui.label(
                egui::RichText::new("Zero-tray background overlay launcher (Ctrl+Space) that auto-starts and closes with EffectCraft.")
                    .color(egui::Color32::from_rgb(172, 176, 188)),
            );
            ui.separator();

            if !self.finished {
                ui.label(
                    egui::RichText::new(format!(
                        "EffectCraft helper: {}",
                        self.opts.ec_config_dir.join("helpers").join(HELPER_EXE_NAME).display()
                    ))
                    .size(12.0)
                    .color(egui::Color32::from_rgb(190, 194, 204)),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "EffectCraft bridge: {}",
                        self.opts.ec_config_dir.join("Scripts\\Startup").join(BRIDGE_FILENAME).display()
                    ))
                    .size(12.0)
                    .color(egui::Color32::from_rgb(190, 194, 204)),
                );

                if !self.uninstall_mode {
                    ui.add_space(4.0);
                    ui.checkbox(
                        &mut self.opts.enable_ec_scripting_net,
                        "Enable EffectCraft scripting network bridge permission in prefs.json",
                    );
                    ui.checkbox(
                        &mut self.opts.start_if_ec_open,
                        "Start immediately if EffectCraft is already open",
                    );
                }

                if let Some(err) = &self.error {
                    ui.colored_label(egui::Color32::from_rgb(245, 100, 100), err);
                }

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let primary_label = if self.uninstall_mode { "Uninstall" } else { "Install" };
                    let btn = egui::Button::new(egui::RichText::new(primary_label).color(egui::Color32::WHITE).strong())
                        .fill(egui::Color32::from_rgb(28, 126, 214))
                        .min_size(egui::vec2(110.0, 32.0));
                    if ui.add(btn).clicked() {
                        let res = if self.uninstall_mode {
                            perform_uninstall(&self.opts)
                        } else {
                            perform_install(&self.opts)
                        };
                        match res {
                            Ok(lines) => {
                                self.log = lines;
                                self.error = None;
                                self.finished = true;
                            }
                            Err(e) => self.error = Some(e),
                        }
                    }

                    if !self.uninstall_mode && ui.button("Uninstall Existing").clicked() {
                        match perform_uninstall(&self.opts) {
                            Ok(lines) => {
                                self.log = lines;
                                self.error = None;
                                self.finished = true;
                            }
                            Err(e) => self.error = Some(e),
                        }
                    }

                    if ui.button("Cancel").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            } else {
                ui.colored_label(
                    egui::Color32::from_rgb(80, 210, 110),
                    if self.uninstall_mode {
                        "Uninstall complete."
                    } else {
                        "Installation complete! Open (or restart) EffectCraft and press Ctrl+Space."
                    },
                );
                ui.add_space(4.0);
                for line in &self.log {
                    ui.label(
                        egui::RichText::new(format!("• {line}"))
                            .size(12.0)
                            .color(egui::Color32::from_rgb(210, 214, 222)),
                    );
                }
                ui.add_space(12.0);
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("Finish").color(egui::Color32::WHITE).strong())
                            .fill(egui::Color32::from_rgb(28, 126, 214))
                            .min_size(egui::vec2(100.0, 32.0)),
                    )
                    .clicked()
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        });
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let silent = args.iter().any(|a| a == "--silent" || a == "/S");
    let uninstall = args.iter().any(|a| a == "--uninstall" || a == "/U");
    let opts = InstallOptions::default();

    if silent {
        let res = if uninstall {
            perform_uninstall(&opts)
        } else {
            perform_install(&opts)
        };
        if let Err(e) = res {
            eprintln!("Setup failed: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("{APP_DISPLAY_NAME} Setup"))
            .with_inner_size([540.0, 290.0])
            .with_resizable(false),
        ..Default::default()
    };

    eframe::run_native(
        &format!("{APP_DISPLAY_NAME} Setup"),
        options,
        Box::new(move |_cc| {
            Ok(Box::new(SetupGui {
                opts,
                uninstall_mode: uninstall,
                finished: false,
                error: None,
                log: Vec::new(),
            }))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enables_allow_scripts_without_losing_other_prefs() {
        let dir = std::env::temp_dir().join("ql-setup-prefs-test");
        let _ = fs::create_dir_all(&dir);
        let prefs = dir.join("prefs.json");
        fs::write(
            &prefs,
            r#"{"appearance":{"theme":"dark"},"scripting":{"allowScriptsWriteFiles":false,"editorFontSize":13}}"#,
        )
        .unwrap();

        let changed = enable_allow_scripts_in_prefs(&dir).unwrap();
        assert!(changed);
        let doc: Value = serde_json::from_slice(&fs::read(&prefs).unwrap()).unwrap();
        assert_eq!(doc["scripting"]["allowScriptsWriteFiles"], Value::Bool(true));
        assert_eq!(doc["scripting"]["editorFontSize"], Value::from(13));
        assert_eq!(doc["appearance"]["theme"], Value::from("dark"));

        // Second call is a no-op
        assert!(!enable_allow_scripts_in_prefs(&dir).unwrap());
        let _ = fs::remove_dir_all(&dir);
    }
}
