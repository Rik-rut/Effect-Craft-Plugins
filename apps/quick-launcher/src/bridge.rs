use crate::catalog::{CatalogItem, ItemKind, builtin_actions, scan_user_presets};
use crate::state::{AppConfig, effectcraft_config_dir};
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeKind {
    None,
    ControlChannel,
    StartupBridge,
}

impl BridgeKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Not connected",
            Self::ControlChannel => "Control Channel",
            Self::StartupBridge => "Startup Bridge",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct EditorSelectionState {
    pub connected: bool,
    pub bridge: BridgeKind,
    pub has_comp: bool,
    pub selected_layers: usize,
    pub hint: String,
}

impl Default for BridgeKind {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Clone, Debug)]
struct ControlEndpoint {
    port: u16,
    token: String,
}

#[derive(Clone, Debug)]
struct StartupEndpoint {
    port: u16,
    token: String,
}

/// Discovers an active Control Channel (`%APPDATA%\EffectCraft\control\<port>.token`).
fn discover_control_channel() -> Option<ControlEndpoint> {
    let control_dir = effectcraft_config_dir().join("control");
    let entries = fs::read_dir(control_dir).ok()?;
    let mut found: Vec<(std::time::SystemTime, ControlEndpoint)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "token")
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            && let Ok(port) = stem.parse::<u16>()
            && let Ok(token) = fs::read_to_string(&path)
        {
            let token = token.trim().to_string();
            if token.len() == 64 {
                let mtime = entry.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                found.push((mtime, ControlEndpoint { port, token }));
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().next().map(|(_, ep)| ep)
}

/// Discovers the Startup Script Bridge (`%APPDATA%\EffectCraft\script_settings.json`).
fn discover_startup_bridge() -> Option<StartupEndpoint> {
    let path = effectcraft_config_dir().join("script_settings.json");
    let bytes = fs::read(path).ok()?;
    let doc: Value = serde_json::from_slice(&bytes).ok()?;
    let raw = doc.get("Quick Launcher Bridge")?.get("connection")?.as_str()?;
    let conn: Value = serde_json::from_str(raw).ok()?;
    let port = conn.get("port")?.as_u64()? as u16;
    let token = conn.get("token")?.as_str()?.to_string();
    if port == 0 || token.is_empty() {
        return None;
    }
    Some(StartupEndpoint { port, token })
}

fn connect_local(port: u16) -> Result<TcpStream, String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let stream = TcpStream::connect_timeout(&addr, Duration::from_millis(250))
        .map_err(|e| format!("Cannot connect to 127.0.0.1:{port}: {e}"))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(4)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    Ok(stream)
}

fn control_call(ep: &ControlEndpoint, method: &str, params: Value) -> Result<Value, String> {
    let mut stream = connect_local(ep.port)?;
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);

    let auth_req = json!({"id": 1, "method": "auth", "params": {"token": ep.token}});
    writeln!(stream, "{auth_req}").map_err(|e| e.to_string())?;
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    let auth_res: Value = serde_json::from_str(&line).map_err(|e| format!("Bad auth reply: {e}"))?;
    if !auth_res.get("ok").and_then(Value::as_bool).unwrap_or(false) {
        return Err(auth_res
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Control authentication failed")
            .to_string());
    }

    let req = json!({"id": 2, "method": method, "params": params});
    writeln!(stream, "{req}").map_err(|e| e.to_string())?;
    line.clear();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    let res: Value = serde_json::from_str(&line).map_err(|e| format!("Bad reply: {e}"))?;
    if !res.get("ok").and_then(Value::as_bool).unwrap_or(false) {
        return Err(res.get("error").and_then(Value::as_str).unwrap_or("Command failed").to_string());
    }
    Ok(res.get("result").cloned().unwrap_or(Value::Null))
}

fn startup_call(ep: &StartupEndpoint, op: &str, params: Value) -> Result<Value, String> {
    let mut stream = connect_local(ep.port)?;
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let req = json!({"token": ep.token, "op": op, "params": params});
    writeln!(stream, "{req}").map_err(|e| e.to_string())?;
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    let res: Value = serde_json::from_str(&line).map_err(|e| format!("Bad bridge reply: {e}"))?;
    if !res.get("ok").and_then(Value::as_bool).unwrap_or(false) {
        return Err(res.get("error").and_then(Value::as_str).unwrap_or("Bridge error").to_string());
    }
    Ok(res.get("result").cloned().unwrap_or(Value::Null))
}

pub fn query_selection_state() -> EditorSelectionState {
    if let Some(ep) = discover_control_channel()
        && let Ok(val) = control_call(&ep, "engine.execute", json!({"command": "editor.state", "params": {}}))
    {
        let has_comp = val.get("active_comp").is_some_and(|v| !v.is_null())
            || val.get("activeComp").is_some_and(|v| !v.is_null());
        let selected_layers = val
            .get("selected_layers")
            .or_else(|| val.get("selectedLayers"))
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        return EditorSelectionState {
            connected: true,
            bridge: BridgeKind::ControlChannel,
            has_comp,
            selected_layers,
            hint: String::new(),
        };
    }

    if let Some(ep) = discover_startup_bridge()
        && let Ok(val) = startup_call(&ep, "state", json!({}))
    {
        return EditorSelectionState {
            connected: true,
            bridge: BridgeKind::StartupBridge,
            has_comp: val.get("hasComp").and_then(Value::as_bool).unwrap_or(false),
            selected_layers: val.get("selectedLayers").and_then(Value::as_u64).unwrap_or(0) as usize,
            hint: String::new(),
        };
    }

    let hint = if !effectcraft_config_dir()
        .join("Scripts")
        .join("Startup")
        .join("Quick Launcher Bridge.jsx")
        .exists()
    {
        "Run QuickLauncher-Setup.exe to install the EffectCraft bridge."
    } else {
        "Enable Settings > Scripting > Allow Scripts to Write Files, then restart EffectCraft."
    };

    EditorSelectionState {
        connected: false,
        bridge: BridgeKind::None,
        has_comp: false,
        selected_layers: 0,
        hint: hint.to_string(),
    }
}

pub fn fetch_catalog(cfg: &AppConfig) -> Result<(BridgeKind, Vec<CatalogItem>), String> {
    let mut items = Vec::new();
    let kind;

    if let Some(ep) = discover_control_channel()
        && let Ok(fx_val) = control_call(&ep, "engine.execute", json!({"command": "effect.list", "params": {}}))
    {
        append_effects(&mut items, &fx_val);
        if let Ok(bp_val) = control_call(&ep, "engine.execute", json!({"command": "anim.builtinPresets", "params": {}})) {
            append_builtin_presets(&mut items, &bp_val);
        }
        kind = BridgeKind::ControlChannel;
    } else if let Some(ep) = discover_startup_bridge()
        && let Ok(cat) = startup_call(&ep, "catalog", json!({}))
    {
        if let Some(fx_val) = cat.get("effects") {
            append_effects(&mut items, fx_val);
        }
        if let Some(bp_val) = cat.get("presets") {
            append_builtin_presets(&mut items, bp_val);
        }
        kind = BridgeKind::StartupBridge;
    } else {
        return Err("Not connected to EffectCraft.".into());
    }

    items.extend(scan_user_presets(&cfg.user_presets_dir));
    items.extend(builtin_actions());
    Ok((kind, items))
}

fn append_effects(items: &mut Vec<CatalogItem>, val: &Value) {
    if let Some(arr) = val.as_array() {
        for fx in arr {
            if let (Some(id), Some(name)) = (fx.get("id").and_then(Value::as_str), fx.get("name").and_then(Value::as_str)) {
                let cat = fx.get("category").and_then(Value::as_str).unwrap_or("Effect");
                items.push(CatalogItem::new(format!("fx:{id}"), ItemKind::Effect, name, cat, id, id));
            }
        }
    }
}

fn append_builtin_presets(items: &mut Vec<CatalogItem>, val: &Value) {
    if let Some(arr) = val.as_array() {
        for bp in arr {
            if let (Some(id), Some(name)) = (bp.get("id").and_then(Value::as_str), bp.get("name").and_then(Value::as_str)) {
                let cat = bp.get("category").and_then(Value::as_str).unwrap_or("Preset");
                items.push(CatalogItem::new(format!("bp:{id}"), ItemKind::BuiltinPreset, name, cat, id, id));
            }
        }
    }
}

pub fn execute_engine_command(command: &str, params: Value, undo: Option<&str>) -> Result<Value, String> {
    if let Some(ep) = discover_control_channel() {
        return control_call(&ep, "engine.execute", json!({"command": command, "params": params}));
    }
    if let Some(ep) = discover_startup_bridge() {
        return startup_call(
            &ep,
            "exec",
            json!({"command": command, "params": params, "undo": undo.unwrap_or("")}),
        );
    }
    Err("Not connected to EffectCraft.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_effect_and_preset_catalog_payloads() {
        let fx = json!([
            {"id": "ec.blur.gaussian", "name": "Gaussian Blur", "category": "Blur & Sharpen"}
        ]);
        let bp = json!([
            {"id": "fade-in", "name": "Fade In", "category": "Transitions"}
        ]);
        let mut items = Vec::new();
        append_effects(&mut items, &fx);
        append_builtin_presets(&mut items, &bp);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].key, "fx:ec.blur.gaussian");
        assert_eq!(items[1].key, "bp:fade-in");
    }
}
