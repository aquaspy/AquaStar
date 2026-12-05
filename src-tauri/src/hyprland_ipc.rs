//! Hyprland command and event sockets. No hyprctl, and no config files.

#[cfg(unix)]
use std::time::Duration;

const APP_ID: &str = "io.github.aquaspy.aquastar-lite";
const SHIFT: u32 = 1 << 0;
const CTRL: u32 = 1 << 2;
const ALT: u32 = 1 << 3;
const SUPER: u32 = 1 << 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Provider {
    Lua,
    Hyprlang,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LifeEvent {
    GameStarted,
    ConfigReloaded,
    GameExited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LifeEffect {
    Install,
    Uninstall,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Chord {
    pub portal_id: String,
    pub trigger: String,
    pub description: &'static str,
}

pub(crate) fn life_effects(events: &[LifeEvent]) -> Vec<LifeEffect> {
    let mut installed = false;
    let mut effects = Vec::new();
    for event in events {
        match event {
            LifeEvent::GameStarted if !installed => {
                installed = true;
                effects.push(LifeEffect::Install);
            }
            LifeEvent::ConfigReloaded if installed => effects.push(LifeEffect::Install),
            LifeEvent::GameExited if installed => {
                installed = false;
                effects.push(LifeEffect::Uninstall);
            }
            _ => {}
        }
    }
    effects
}

pub(crate) fn framed_request(command: &str, json: bool) -> String {
    if json {
        format!("j/{command}")
    } else {
        format!("/{command}")
    }
}

pub(crate) fn provider_from_status(body: &str) -> Option<Provider> {
    let value: serde_json::Value = serde_json::from_str(body.trim()).ok()?;
    match value.get("configProvider").and_then(|item| item.as_str())? {
        "lua" => Some(Provider::Lua),
        "hyprlang" => Some(Provider::Hyprlang),
        _ => None,
    }
}

pub(crate) fn provider_from_keyword_probe(body: &str) -> Option<Provider> {
    if body.contains("non-legacy parsers") {
        Some(Provider::Lua)
    } else if body.contains("Invalid input") {
        Some(Provider::Hyprlang)
    } else {
        None
    }
}

pub(crate) fn hyprland_trigger(accelerator: &crate::profile::Accelerator) -> Option<String> {
    let mut modifiers = Vec::new();
    if accelerator.control || accelerator.command_or_control {
        modifiers.push("CTRL");
    }
    if accelerator.alt {
        modifiers.push("ALT");
    }
    if accelerator.shift {
        modifiers.push("SHIFT");
    }
    if accelerator.meta {
        modifiers.push("SUPER");
    }
    let key = match accelerator.key.to_ascii_lowercase().as_str() {
        "space" => "SPACE".to_string(),
        "enter" | "return" => "RETURN".to_string(),
        "esc" | "escape" => "ESC".to_string(),
        "tab" => "TAB".to_string(),
        "backspace" => "BACKSPACE".to_string(),
        "delete" => "DELETE".to_string(),
        "insert" => "INSERT".to_string(),
        "home" => "HOME".to_string(),
        "end" => "END".to_string(),
        "pageup" => "PAGE_UP".to_string(),
        "pagedown" => "PAGE_DOWN".to_string(),
        "up" | "arrowup" => "UP".to_string(),
        "down" | "arrowdown" => "DOWN".to_string(),
        "left" | "arrowleft" => "LEFT".to_string(),
        "right" | "arrowright" => "RIGHT".to_string(),
        "-" => "MINUS".to_string(),
        "=" => "EQUAL".to_string(),
        "," => "COMMA".to_string(),
        "." => "PERIOD".to_string(),
        "/" => "SLASH".to_string(),
        ";" => "SEMICOLON".to_string(),
        "'" => "APOSTROPHE".to_string(),
        "[" => "BRACKETLEFT".to_string(),
        "]" => "BRACKETRIGHT".to_string(),
        "\\" => "BACKSLASH".to_string(),
        "`" => "GRAVE".to_string(),
        _ if accelerator.key.chars().all(|ch| ch.is_ascii_alphanumeric()) => {
            accelerator.key.to_ascii_uppercase()
        }
        _ => return None,
    };
    modifiers.push(key.as_str());
    Some(modifiers.join(" + "))
}

fn action_description(id: &str) -> &'static str {
    match id {
        "sshot" => "AquaStar NEO screenshot",
        "record" => "AquaStar NEO start/stop recording",
        "help" => "AquaStar NEO help",
        "settings" => "AquaStar NEO preferences",
        "wiki" => "AquaStar NEO AQW Wiki",
        "account" => "AquaStar NEO AQW Account",
        "design" => "AquaStar NEO AQW Design Notes",
        "charpage" => "AquaStar NEO AQW Character Page",
        "newAqw" => "AquaStar NEO new AQW instance",
        "dragon" => "AquaStar NEO DragonFable instance",
        "reminders" => "AquaStar NEO reminders",
        "todo" => "AquaStar NEO to-do list",
        "inventory" => "AquaStar NEO inventory",
        "strategy" => "AquaStar NEO strategy",
        _ => "AquaStar NEO shortcut",
    }
}

pub(crate) fn planned_chords() -> Vec<Chord> {
    let settings = crate::profile::merged_settings(&crate::profile::live_files());
    let mut chords = Vec::new();
    for bind in crate::manifest::keybinds() {
        let mut ordinal = 0usize;
        for accelerator in crate::manifest::accelerators(&bind, settings.get(&bind.id)) {
            let portal_id = crate::capture::portal_ids::portal_id(&bind.id, ordinal);
            ordinal += 1;
            let Some(accelerator) = crate::profile::parse_accelerator(&accelerator) else {
                continue;
            };
            let Some(trigger) = hyprland_trigger(&accelerator) else {
                continue;
            };
            chords.push(Chord {
                portal_id,
                trigger,
                description: action_description(&bind.id),
            });
        }
    }
    chords
}

fn chords_from_pairs(pairs: &[(String, String)]) -> Vec<Chord> {
    let mut ordinals = std::collections::HashMap::<String, usize>::new();
    let mut chords = Vec::new();
    for (action, accelerator) in pairs {
        let ordinal = ordinals.entry(action.clone()).or_insert(0);
        let portal_id = crate::capture::portal_ids::portal_id(action, *ordinal);
        *ordinal += 1;
        let Some(parsed) = crate::profile::parse_accelerator(accelerator) else {
            continue;
        };
        let Some(trigger) = hyprland_trigger(&parsed) else {
            continue;
        };
        chords.push(Chord {
            portal_id,
            trigger,
            description: action_description(action),
        });
    }
    chords
}

fn trigger_parts(trigger: &str) -> Option<(u32, String)> {
    let mut tokens: Vec<&str> = trigger.split(" + ").filter(|token| !token.is_empty()).collect();
    let key = tokens.pop()?.to_string();
    let mut mask = 0u32;
    for token in tokens {
        mask |= match token {
            "SHIFT" => SHIFT,
            "CTRL" => CTRL,
            "ALT" => ALT,
            "SUPER" => SUPER,
            _ => return None,
        };
    }
    Some((mask, key))
}

pub(crate) fn occupied_triggers(binds_json: &str, triggers: &[String]) -> Option<Vec<String>> {
    let rows: Vec<serde_json::Value> = serde_json::from_str(binds_json).ok()?;
    let mut occupied = Vec::new();
    for trigger in triggers {
        let Some((mask, key)) = trigger_parts(trigger) else {
            continue;
        };
        let taken = rows.iter().any(|row| {
            let same_key = row
                .get("key")
                .and_then(|value| value.as_str())
                .is_some_and(|existing| existing.eq_ignore_ascii_case(&key));
            let same_mask = row
                .get("modmask")
                .and_then(|value| value.as_u64())
                .is_some_and(|existing| existing == u64::from(mask));
            same_key && same_mask
        });
        if taken {
            occupied.push(trigger.clone());
        }
    }
    Some(occupied)
}

fn lua_quote(text: &str) -> String {
    let mut quoted = String::from('"');
    for character in text.chars() {
        match character {
            '\\' => quoted.push_str("\\\\"),
            '"' => quoted.push_str("\\\""),
            '\n' => quoted.push_str("\\n"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

pub(crate) fn lua_bind_script(chords: &[Chord]) -> String {
    let mut script = String::from(
        "if _G.aquastar_neo_binds then\n\
         for _, bind in ipairs(_G.aquastar_neo_binds) do\n\
         if bind then bind:remove() end\n\
         end\n\
         end\n\
         _G.aquastar_neo_binds = {}\n\
         local function aquastar_neo_press(id)\n\
         return function()\n\
         local window = hl.get_active_window()\n\
         local pid = window and window.pid\n\
         local class = window and (window.class or window.initial_class)\n\
         local allowed = pid and _G.aquastar_neo_pids and _G.aquastar_neo_pids[pid]\n\
         if not allowed and not pid and class == \"com.artix.GamesLauncher\" then\n\
         allowed = true\n\
         end\n\
         if allowed then\n\
         hl.dispatch(hl.dsp.global(\"io.github.aquaspy.aquastar-lite:\" .. id))\n\
         return { ok = true }\n\
         end\n\
         return { ok = false, pass_event = true }\n\
         end\n\
         end\n",
    );
    for chord in chords {
        script.push_str(&format!(
            "_G.aquastar_neo_binds[#_G.aquastar_neo_binds + 1] = hl.bind({}, aquastar_neo_press({}), {{ auto_consuming = true, description = {} }})\n",
            lua_quote(&chord.trigger),
            lua_quote(&chord.portal_id),
            lua_quote(chord.description)
        ));
    }
    script
}

pub(crate) fn lua_remove_script() -> &'static str {
    "if _G.aquastar_neo_binds then\n\
     for _, bind in ipairs(_G.aquastar_neo_binds) do\n\
     if bind then bind:remove() end\n\
     end\n\
     end\n\
     _G.aquastar_neo_binds = nil\n\
     _G.aquastar_neo_pids = nil\n"
}

pub(crate) fn lua_pids_script(pids: &[u32]) -> String {
    let entries: Vec<_> = pids.iter().map(|pid| format!("[{pid}]=true")).collect();
    format!("_G.aquastar_neo_pids = {{{}}}", entries.join(","))
}

pub(crate) fn keyword_accepted(body: &str) -> bool {
    let body = body.trim();
    body.is_empty() || body.eq_ignore_ascii_case("ok")
}

pub(crate) fn keyword_lines(trigger: &str, portal_id: &str) -> Option<(String, String)> {
    let (_, key) = trigger_parts(trigger)?;
    let modifiers: Vec<&str> = trigger
        .split(" + ")
        .filter(|token| *token != key)
        .collect();
    let mods = modifiers.join(" ");
    let argument = format!("{APP_ID}:{portal_id}");
    let bind = format!("keyword bindt {mods}, {key}, global, {argument}");
    let unbind = format!("keyword unbind {mods}, {key}");
    Some((bind, unbind))
}

pub(crate) fn is_config_reloaded(line: &str) -> bool {
    let line = line.trim_end_matches(['\n', '\r']);
    line == "configreloaded>>" || line.starts_with("configreloaded>>")
}

#[derive(Clone, Debug)]
pub(crate) struct StatusNote {
    pub installed: bool,
    pub message: String,
}

fn note_message(installed: bool, skipped: &[String], failed: bool) -> String {
    if failed {
        return "Hyprland did not answer, so shortcuts stay on the tray menu.".into();
    }
    let mut message = if installed {
        "Shortcuts are active while this game is running and are removed when it exits."
            .to_string()
    } else {
        "Shortcuts are added while a game is running and removed when it exits.".to_string()
    };
    if !skipped.is_empty() {
        message.push_str(" Already bound, so left unchanged: ");
        message.push_str(&skipped.join(", "));
        message.push('.');
    }
    message
}

struct Runtime {
    installed: bool,
    pids: Vec<u32>,
    skipped: Vec<String>,
    failed: bool,
    unbinds: Vec<String>,
    provider: Option<Provider>,
    watcher_started: bool,
    busy: bool,
    generation: u64,
    want_running: bool,
    want_pids: Vec<u32>,
    extras: Vec<(String, String)>,
    want_extras: Vec<(String, String)>,
}

fn runtime() -> &'static std::sync::Mutex<Runtime> {
    static RUNTIME: std::sync::OnceLock<std::sync::Mutex<Runtime>> = std::sync::OnceLock::new();
    RUNTIME.get_or_init(|| {
        std::sync::Mutex::new(Runtime {
            installed: false,
            pids: Vec::new(),
            skipped: Vec::new(),
            failed: false,
            unbinds: Vec::new(),
            provider: None,
            watcher_started: false,
            busy: false,
            generation: 0,
            want_running: false,
            want_pids: Vec::new(),
            extras: Vec::new(),
            want_extras: Vec::new(),
        })
    })
}

pub(crate) fn status_note() -> StatusNote {
    let runtime = runtime().lock().unwrap_or_else(|error| error.into_inner());
    StatusNote {
        installed: runtime.installed,
        message: note_message(runtime.installed, &runtime.skipped, runtime.failed),
    }
}

pub(crate) fn sync_running(running: bool, game_pids: &[u32], extras: &[(String, String)]) {
    #[cfg(unix)]
    {
        let Some(paths) = socket_paths() else {
            return;
        };
        let mut pids: Vec<u32> = game_pids.to_vec();
        pids.push(std::process::id());
        pids.sort_unstable();
        pids.dedup();
        let start_worker = {
            let mut state = runtime().lock().unwrap_or_else(|error| error.into_inner());
            if !state.watcher_started {
                state.watcher_started = true;
                let events = paths.1.clone();
                std::thread::spawn(move || watch_events(events));
            }
            state.generation = state.generation.wrapping_add(1);
            state.failed = false;
            state.want_running = running;
            state.want_pids = pids;
            state.want_extras = extras.to_vec();
            if state.busy {
                false
            } else {
                state.busy = true;
                true
            }
        };
        if start_worker {
            let command = paths.0;
            std::thread::spawn(move || worker(command));
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (running, game_pids, extras);
    }
}

#[cfg(unix)]
enum Decision {
    Install {
        pids: Vec<u32>,
        extras: Vec<(String, String)>,
    },
    Pids(Vec<u32>),
    Uninstall,
}

#[cfg(unix)]
fn socket_paths() -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    let signature = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    if signature.is_empty() {
        return None;
    }
    let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    if runtime_dir.is_empty() {
        return None;
    }
    let dir = std::path::PathBuf::from(runtime_dir)
        .join("hypr")
        .join(signature);
    Some((dir.join(".socket.sock"), dir.join(".socket2.sock")))
}

#[cfg(unix)]
fn exchange(socket: &std::path::Path, payload: &str) -> Result<String, String> {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    let mut stream = UnixStream::connect(socket).map_err(|error| error.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| error.to_string())?;
    stream
        .write_all(payload.as_bytes())
        .map_err(|error| error.to_string())?;
    stream
        .shutdown(std::net::Shutdown::Write)
        .map_err(|error| error.to_string())?;
    let mut body = String::new();
    stream
        .read_to_string(&mut body)
        .map_err(|error| error.to_string())?;
    Ok(body)
}

#[cfg(unix)]
fn detect_provider(socket: &std::path::Path) -> Option<Provider> {
    if let Ok(body) = exchange(socket, &framed_request("status", true)) {
        if let Some(provider) = provider_from_status(&body) {
            return Some(provider);
        }
    }
    let probe = exchange(socket, &framed_request("keyword aquastar_neo_probe", false)).ok()?;
    provider_from_keyword_probe(&probe)
}

#[cfg(unix)]
fn next_decision(state: &Runtime) -> Option<Decision> {
    if state.failed {
        return None;
    }
    if state.want_running && (!state.installed || state.extras != state.want_extras) {
        Some(Decision::Install {
            pids: state.want_pids.clone(),
            extras: state.want_extras.clone(),
        })
    } else if state.want_running
        && state.installed
        && state.provider == Some(Provider::Lua)
        && state.pids != state.want_pids
    {
        Some(Decision::Pids(state.want_pids.clone()))
    } else if !state.want_running && state.installed {
        Some(Decision::Uninstall)
    } else {
        None
    }
}

#[cfg(unix)]
fn worker(socket: std::path::PathBuf) {
    loop {
        let (generation, decision) = {
            let state = runtime().lock().unwrap_or_else(|error| error.into_inner());
            (state.generation, next_decision(&state))
        };
        let Some(decision) = decision else {
            let mut state = runtime().lock().unwrap_or_else(|error| error.into_inner());
            if state.generation == generation {
                state.busy = false;
                break;
            }
            continue;
        };
        apply(&socket, decision);
        let mut state = runtime().lock().unwrap_or_else(|error| error.into_inner());
        if state.generation == generation && next_decision(&state).is_none() {
            state.busy = false;
            break;
        }
    }
}

#[cfg(unix)]
fn apply(socket: &std::path::Path, decision: Decision) {
    static IO: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _gate = IO.lock().unwrap_or_else(|error| error.into_inner());
    match decision {
        Decision::Install { pids, extras } => install_binds(socket, &pids, &extras),
        Decision::Pids(pids) => {
            let script = lua_pids_script(&pids);
            let request = framed_request(&format!("eval {script}"), false);
            if exchange(socket, &request).is_ok() {
                let mut state = runtime().lock().unwrap_or_else(|error| error.into_inner());
                state.pids = pids;
            }
        }
        Decision::Uninstall => uninstall_binds(socket),
    }
}

#[cfg(unix)]
fn install_binds(socket: &std::path::Path, pids: &[u32], extras: &[(String, String)]) {
    let Some(provider) = detect_provider(socket) else {
        let mut state = runtime().lock().unwrap_or_else(|error| error.into_inner());
        state.failed = true;
        state.installed = false;
        return;
    };
    let Ok(binds) = exchange(socket, &framed_request("binds", true)) else {
        let mut state = runtime().lock().unwrap_or_else(|error| error.into_inner());
        state.failed = true;
        state.installed = false;
        return;
    };
    let mut chords = planned_chords();
    chords.extend(chords_from_pairs(extras));
    let triggers: Vec<_> = chords.iter().map(|chord| chord.trigger.clone()).collect();
    let Some(skipped) = occupied_triggers(&binds, &triggers) else {
        let mut state = runtime().lock().unwrap_or_else(|error| error.into_inner());
        state.failed = true;
        state.installed = false;
        return;
    };
    let kept: Vec<_> = chords
        .into_iter()
        .filter(|chord| !skipped.contains(&chord.trigger))
        .collect();
    let installed = match provider {
        Provider::Lua => {
            let script = lua_bind_script(&kept);
            let bound = exchange(socket, &framed_request(&format!("eval {script}"), false));
            let listed = exchange(
                socket,
                &framed_request(&format!("eval {}", lua_pids_script(pids)), false),
            );
            bound.is_ok() && listed.is_ok()
        }
        Provider::Hyprlang => {
            let mut unbinds = Vec::new();
            let mut ok = true;
            for chord in &kept {
                let Some((bind, unbind)) = keyword_lines(&chord.trigger, &chord.portal_id) else {
                    continue;
                };
                match exchange(socket, &framed_request(&bind, false)) {
                    Ok(body) if keyword_accepted(&body) => unbinds.push(unbind),
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                for unbind in &unbinds {
                    let _ = exchange(socket, &framed_request(unbind, false));
                }
                unbinds.clear();
            }
            {
                let mut state = runtime().lock().unwrap_or_else(|error| error.into_inner());
                state.unbinds = unbinds;
            }
            ok
        }
    };
    let mut state = runtime().lock().unwrap_or_else(|error| error.into_inner());
    state.failed = !installed;
    state.installed = installed;
    state.provider = installed.then_some(provider);
    state.pids = if installed { pids.to_vec() } else { Vec::new() };
    state.extras = if installed {
        extras.to_vec()
    } else {
        Vec::new()
    };
    state.skipped = skipped;
}

#[cfg(unix)]
fn uninstall_binds(socket: &std::path::Path) {
    let provider = runtime()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .provider;
    match provider {
        Some(Provider::Lua) | None => {
            let _ = exchange(
                socket,
                &framed_request(&format!("eval {}", lua_remove_script()), false),
            );
        }
        Some(Provider::Hyprlang) => {
            let unbinds = runtime()
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .unbinds
                .clone();
            for unbind in unbinds {
                let _ = exchange(socket, &framed_request(&unbind, false));
            }
        }
    }
    let mut state = runtime().lock().unwrap_or_else(|error| error.into_inner());
    state.installed = false;
    state.pids.clear();
    state.extras.clear();
    state.unbinds.clear();
    state.provider = None;
    state.skipped.clear();
}

#[cfg(unix)]
fn watch_events(socket: std::path::PathBuf) {
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixStream;
    loop {
        let stream = match UnixStream::connect(&socket) {
            Ok(stream) => stream,
            Err(_) => {
                std::thread::sleep(Duration::from_secs(1));
                continue;
            }
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
        let mut lines = BufReader::new(stream);
        let mut line = String::new();
        loop {
            line.clear();
            match lines.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    if is_config_reloaded(&line) {
                        reinstall_after_reload();
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::TimedOut || error.kind() == std::io::ErrorKind::WouldBlock => {
                    continue;
                }
                Err(_) => break,
            }
        }
    }
}

#[cfg(unix)]
fn reinstall_after_reload() {
    let Some(paths) = socket_paths() else {
        return;
    };
    let pids = {
        let state = runtime().lock().unwrap_or_else(|error| error.into_inner());
        if !state.installed {
            return;
        }
        state.pids.clone()
    };
    let extras = {
        let state = runtime().lock().unwrap_or_else(|error| error.into_inner());
        state.want_extras.clone()
    };
    apply(
        &paths.0,
        Decision::Install { pids, extras },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_prefixed_and_eval_is_not_batched() {
        assert_eq!(framed_request("status", true), "j/status");
        let script = lua_bind_script(&[Chord {
            portal_id: "wiki".into(),
            trigger: "ALT + W".into(),
            description: "AquaStar NEO AQW Wiki",
        }]);
        let eval = framed_request(&format!("eval {script}"), false);
        assert!(eval.starts_with("/eval "));
        assert!(!eval.contains("[[BATCH]]"));
        assert!(script.contains("auto_consuming"));
        assert!(script.contains(":remove"));
        assert!(script.contains("wiki"));
        assert!(script.contains("com.artix.GamesLauncher"));
        assert!(!script.contains("hl.unbind"));
    }

    #[test]
    fn a_running_game_installs_once_and_a_reload_installs_again() {
        assert_eq!(
            life_effects(&[
                LifeEvent::GameStarted,
                LifeEvent::ConfigReloaded,
                LifeEvent::GameExited
            ]),
            vec![
                LifeEffect::Install,
                LifeEffect::Install,
                LifeEffect::Uninstall
            ]
        );
        assert_eq!(
            life_effects(&[LifeEvent::GameStarted, LifeEvent::GameStarted]),
            vec![LifeEffect::Install]
        );
    }

    #[test]
    fn status_json_and_a_harmless_keyword_name_the_provider() {
        assert_eq!(
            provider_from_status("{\"configProvider\":\"lua\"}"),
            Some(Provider::Lua)
        );
        assert_eq!(
            provider_from_status("{\"configProvider\":\"hyprlang\"}"),
            Some(Provider::Hyprlang)
        );
        assert_eq!(provider_from_status("not json"), None);
        assert_eq!(
            provider_from_keyword_probe(
                "keyword can't work with non-legacy parsers. Use eval."
            ),
            Some(Provider::Lua)
        );
        assert_eq!(
            provider_from_keyword_probe(
                "Invalid input: command and value not properly formatted"
            ),
            Some(Provider::Hyprlang)
        );
    }

    #[test]
    fn an_existing_trigger_is_left_in_place() {
        let binds = r#"[{"key":"W","modmask":8,"dispatcher":"exec","arg":"kitty"}]"#;
        let skipped = occupied_triggers(binds, &["ALT + W".into(), "ALT + N".into()]).unwrap();
        assert_eq!(skipped, vec!["ALT + W".to_string()]);
        assert!(occupied_triggers("not-json", &["ALT + W".into()]).is_none());
    }

    #[test]
    fn a_keyword_reply_is_accepted_only_when_hyprland_says_ok() {
        assert!(keyword_accepted("ok"));
        assert!(keyword_accepted("ok\n"));
        assert!(keyword_accepted(""));
        assert!(!keyword_accepted(
            "Invalid input: command and value not properly formatted"
        ));
    }

    #[test]
    fn keyword_binds_are_transparent_and_removable() {
        let (bind, unbind) = keyword_lines("ALT + W", "wiki").unwrap();
        assert_eq!(
            bind,
            "keyword bindt ALT, W, global, io.github.aquaspy.aquastar-lite:wiki"
        );
        assert_eq!(unbind, "keyword unbind ALT, W");
    }

    #[test]
    fn config_reload_events_are_recognized() {
        assert!(is_config_reloaded("configreloaded>>\n"));
        assert!(is_config_reloaded("configreloaded>>extra\n"));
        assert!(!is_config_reloaded("openwindow>>kitty\n"));
    }

    #[test]
    fn accelerator_format_matches_hyprland_binding_syntax() {
        for (input, expected) in [
            ("Alt+W", "ALT + W"),
            ("Ctrl+J", "CTRL + J"),
            ("Alt+Shift+PageDown", "ALT + SHIFT + PAGE_DOWN"),
            ("Super+1", "SUPER + 1"),
        ] {
            let accelerator = crate::profile::parse_accelerator(input).unwrap();
            assert_eq!(hyprland_trigger(&accelerator).as_deref(), Some(expected));
        }
    }

    #[cfg(unix)]
    #[test]
    fn one_request_uses_one_connection_and_reads_until_eof() {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixListener;
        let dir = std::env::temp_dir().join(format!(
            "aquastar-hypr-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sock");
        let listener = UnixListener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut got = String::new();
            stream.read_to_string(&mut got).unwrap();
            stream
                .write_all(br#"{"configProvider":"lua"}"#)
                .unwrap();
            got
        });
        let body = exchange(&path, "j/status").unwrap();
        let sent = server.join().unwrap();
        assert_eq!(sent, "j/status");
        assert_eq!(body, r#"{"configProvider":"lua"}"#);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
