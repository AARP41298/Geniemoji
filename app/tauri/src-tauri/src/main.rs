//! Crabemoji: Geniemoji on Tauri 2, a Rust port of app/windowsNlinux/main.js (prototype).
//!
//! Ported: tray menu (language, view style, emoji style, text shortcuts, fullscreen
//! pause, start with Windows, exit),
//! Ctrl+E summon with pause while a fullscreen app is in front, search with recents
//! and text shortcuts, copy + native paste, settings (imported from the Electron app),
//! text-shortcut editor window, About window.
//! Not yet ported: the Twemoji warning dialog.

// Don't open a console window next to the app in release builds on Windows
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod native;
mod search;
mod settings;

use search::EmojiIndex;
use serde::Deserialize;
use serde_json::Value;
use settings::{Settings, TextShortcut, EMOJI_STYLES};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent, Wry,
};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_opener::OpenerExt;

const TRAY_ID: &str = "main";
const FULLSCREEN_POLL: Duration = Duration::from_millis(1500);
const PASTE_DELAY: Duration = Duration::from_millis(100);
const BLUR_RECHECK: Duration = Duration::from_millis(150);
/// Time for an IPC reply to reach the page before we reload it
const IPC_REPLY_GRACE: Duration = Duration::from_millis(50);
const TRAY_ICON: &[u8] = include_bytes!("../icons/tray.png");

fn summon_shortcut() -> Shortcut {
    Shortcut::new(Some(Modifiers::CONTROL), Code::KeyE)
}

struct AppState {
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    index: EmojiIndex,
    /// Ignore blur-to-hide while we hide + paste into the previous app
    inserting: AtomicBool,
}

impl AppState {
    fn update(&self, change: impl FnOnce(&mut Settings)) -> Settings {
        let mut settings = self.settings.lock().unwrap();
        change(&mut settings);
        settings.save(&self.settings_path);
        settings.clone()
    }

    fn snapshot(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }
}

// ---------------------------------------------------------------- tray strings

struct TrayStrings {
    show: &'static str,
    languages: &'static str,
    english: &'static str,
    spanish: &'static str,
    view_style: &'static str,
    list: &'static str,
    grid: &'static str,
    emoji_style: &'static str,
    style_system: &'static str,
    style_twemoji: &'static str,
    style_openmoji: &'static str,
    shortcuts: &'static str,
    add_shortcut: &'static str,
    edit_shortcut: &'static str,
    remove_shortcut: &'static str,
    no_shortcuts: &'static str,
    pause_in_fullscreen: &'static str,
    start_with_windows: &'static str,
    about: &'static str,
    exit: &'static str,
}

const EN: TrayStrings = TrayStrings {
    show: "Show Crabemoji",
    languages: "Languages",
    english: "English",
    spanish: "Spanish",
    view_style: "View style",
    list: "List",
    grid: "Grid",
    emoji_style: "Emoji style",
    style_system: "System",
    style_twemoji: "Twemoji  ⚠",
    style_openmoji: "OpenMoji",
    shortcuts: "Shortcuts",
    add_shortcut: "Add shortcut…",
    edit_shortcut: "Edit",
    remove_shortcut: "Remove",
    no_shortcuts: "No shortcuts yet",
    pause_in_fullscreen: "Pause Ctrl+E in fullscreen apps",
    start_with_windows: "Start with Windows",
    about: "About Crabemoji",
    exit: "Exit",
};

const ES: TrayStrings = TrayStrings {
    show: "Mostrar Crabemoji",
    languages: "Idiomas",
    english: "Inglés",
    spanish: "Español",
    view_style: "Estilo de vista",
    list: "Lista",
    grid: "Cuadrícula",
    emoji_style: "Estilo de emoji",
    style_system: "Sistema",
    style_twemoji: "Twemoji  ⚠",
    style_openmoji: "OpenMoji",
    shortcuts: "Atajos",
    add_shortcut: "Agregar atajo…",
    edit_shortcut: "Editar",
    remove_shortcut: "Eliminar",
    no_shortcuts: "Sin atajos todavía",
    pause_in_fullscreen: "Pausar Ctrl+E en apps de pantalla completa",
    start_with_windows: "Iniciar con Windows",
    about: "Acerca de Crabemoji",
    exit: "Salir",
};

// ---------------------------------------------------------------- tray menu

fn build_tray_menu(app: &AppHandle, s: &Settings) -> tauri::Result<Menu<Wry>> {
    let t = if s.language == "es" { &ES } else { &EN };
    let check = |id: &str, label: &str, checked: bool| {
        CheckMenuItem::with_id(app, id, label, true, checked, None::<&str>)
    };

    let languages = Submenu::with_items(
        app,
        t.languages,
        true,
        &[
            &check("lang:en", t.english, s.language == "en")?,
            &check("lang:es", t.spanish, s.language == "es")?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        t.view_style,
        true,
        &[
            &check("view:list", t.list, s.view_style == "list")?,
            &check("view:grid", t.grid, s.view_style == "grid")?,
        ],
    )?;
    let style = Submenu::with_items(
        app,
        t.emoji_style,
        true,
        &[
            &check("style:system", t.style_system, s.emoji_style == "system")?,
            &check("style:twemoji", t.style_twemoji, s.emoji_style == "twemoji")?,
            &check("style:openmoji", t.style_openmoji, s.emoji_style == "openmoji")?,
        ],
    )?;

    let shortcuts = Submenu::with_items(
        app,
        t.shortcuts,
        true,
        &[
            &MenuItem::with_id(app, "shortcutAdd", t.add_shortcut, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
        ],
    )?;
    if s.text_shortcuts.is_empty() {
        shortcuts.append(&MenuItem::new(app, t.no_shortcuts, false, None::<&str>)?)?;
    }
    for shortcut in &s.text_shortcuts {
        let mut preview: String = shortcut.value.chars().take(28).collect();
        if shortcut.value.chars().count() > 28 {
            preview.push('…');
        }
        // Menus are single-line; "&" would be read as a mnemonic on Windows
        let label = format!("{} → {}", shortcut.trigger, preview)
            .replace(['\r', '\n'], " ")
            .replace('&', "&&");
        let item = Submenu::with_items(
            app,
            label,
            true,
            &[
                &MenuItem::with_id(
                    app,
                    format!("shortcutEdit:{}", shortcut.trigger),
                    t.edit_shortcut,
                    true,
                    None::<&str>,
                )?,
                &MenuItem::with_id(
                    app,
                    format!("shortcutRemove:{}", shortcut.trigger),
                    t.remove_shortcut,
                    true,
                    None::<&str>,
                )?,
            ],
        )?;
        shortcuts.append(&item)?;
    }

    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "show", t.show, true, None::<&str>)?,
            &languages,
            &view,
            &style,
            &shortcuts,
        ],
    )?;
    if native::fullscreen_detection_supported() {
        menu.append(&check("pauseFullscreen", t.pause_in_fullscreen, s.pause_in_fullscreen)?)?;
    }
    // The login entry itself (HKCU\...\Run on Windows) is the source of truth
    let autostart = app.autolaunch().is_enabled().unwrap_or(false);
    menu.append(&check("autostart", t.start_with_windows, autostart)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "about", t.about, true, None::<&str>)?)?;
    menu.append(&MenuItem::with_id(app, "exit", t.exit, true, None::<&str>)?)?;
    Ok(menu)
}

fn refresh_tray_menu(app: &AppHandle, s: &Settings) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else { return };
    match build_tray_menu(app, s) {
        Ok(menu) => {
            let _ = tray.set_menu(Some(menu));
        }
        Err(err) => eprintln!("Could not build tray menu: {err}"),
    }
}

fn on_tray_menu(app: &AppHandle, id: &str) {
    let state = app.state::<AppState>();
    match id {
        "show" => show_window(app),
        "about" => open_about_window(app),
        "shortcutAdd" => open_shortcut_window(app, None),
        "exit" => {
            let _ = app.global_shortcut().unregister_all();
            // Tear the WebView2 windows down first; exiting with them alive makes the
            // WebView2 process log "Failed to unregister class Chrome_WidgetWin_0"
            for w in app.webview_windows().into_values() {
                let _ = w.destroy();
            }
            app.exit(0);
        }
        "pauseFullscreen" => {
            let s = state.update(|s| s.pause_in_fullscreen = !s.pause_in_fullscreen);
            refresh_tray_menu(app, &s);
            sync_summon_shortcut(app);
        }
        "autostart" => {
            let launcher = app.autolaunch();
            let result = if launcher.is_enabled().unwrap_or(false) {
                launcher.disable()
            } else {
                launcher.enable()
            };
            if let Err(err) = result {
                eprintln!("Could not change Start with Windows: {err}");
            }
            refresh_tray_menu(app, &state.snapshot());
        }
        _ => {
            let Some((kind, value)) = id.split_once(':') else { return };
            match kind {
                "shortcutEdit" => return open_shortcut_window(app, Some(value)),
                "shortcutRemove" => {
                    let key = value.to_lowercase();
                    let s = state.update(|s| {
                        s.text_shortcuts.retain(|item| item.trigger.to_lowercase() != key)
                    });
                    return refresh_tray_menu(app, &s);
                }
                _ => {}
            }
            let (event, s) = match kind {
                "lang" => ("language-changed", state.update(|s| s.language = value.into())),
                "view" => ("view-style-changed", state.update(|s| s.view_style = value.into())),
                "style" if EMOJI_STYLES.contains(&value) => {
                    ("emoji-style-changed", state.update(|s| s.emoji_style = value.into()))
                }
                _ => return,
            };
            refresh_tray_menu(app, &s);
            if kind == "view" {
                apply_window_size(app, &s.view_style);
            }
            let _ = app.emit_to("main", event, value);
        }
    }
}

// ---------------------------------------------------------------- main window

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

fn apply_window_size(app: &AppHandle, view_style: &str) {
    if let Some(w) = main_window(app) {
        let height = if view_style == "grid" { 420.0 } else { 240.0 };
        let _ = w.set_size(LogicalSize::new(350.0, height));
    }
}

fn show_window(app: &AppHandle) {
    #[cfg(debug_assertions)]
    eprintln!("[show]");
    if let Some(w) = main_window(app) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn hide_window(app: &AppHandle) {
    #[cfg(debug_assertions)]
    eprintln!("[hide]");
    if let Some(w) = main_window(app) {
        // Reload so the next summon starts with an empty search, like the Electron app
        let _ = w.eval("location.reload()");
        // Minimize + hide hands focus back to the previously active window
        let _ = w.minimize();
        let _ = w.hide();
    }
}

fn toggle_window(app: &AppHandle) {
    match main_window(app).and_then(|w| w.is_visible().ok()) {
        Some(true) => hide_window(app),
        _ => show_window(app),
    }
}

// ---------------------------------------------------------------- About window

fn open_about_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("about") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let language = app.state::<AppState>().snapshot().language;
    let query = serde_json::json!({
        "version": app.package_info().version.to_string(),
        "lang": language,
    });
    // about.html reads ?version=&lang= (like Electron's loadURL); set it before its script runs
    let init = format!(
        "history.replaceState(null, '', '?' + new URLSearchParams({query}).toString());"
    );
    let result = WebviewWindowBuilder::new(app, "about", WebviewUrl::App("public/about.html".into()))
        .title(if language == "es" { ES.about } else { EN.about })
        .inner_size(380.0, 700.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .center()
        .background_color(tauri::window::Color(0x20, 0x20, 0x20, 0xff))
        .initialization_script(&init)
        .build();
    if let Err(err) = result {
        eprintln!("Could not open About window: {err}");
    }
}

// ---------------------------------------------------------------- shortcut editor window

/// Add (None) or edit (Some(trigger)) a text shortcut, like Electron's openShortcutWindow.
fn open_shortcut_window(app: &AppHandle, trigger_to_edit: Option<&str>) {
    if let Some(w) = app.get_webview_window("shortcut") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let query = match trigger_to_edit {
        Some(trigger) => serde_json::json!({ "trigger": trigger }),
        None => serde_json::json!({}),
    };
    // shortcut.js reads ?trigger= (like Electron's loadURL); set it before its script runs
    let init = format!(
        "history.replaceState(null, '', '?' + new URLSearchParams({query}).toString());"
    );
    let result =
        WebviewWindowBuilder::new(app, "shortcut", WebviewUrl::App("public/shortcut.html".into()))
            .title("Crabemoji")
            .inner_size(360.0, 320.0)
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .always_on_top(true)
            .center()
            .background_color(tauri::window::Color(0x20, 0x20, 0x20, 0xff))
            .initialization_script(&init)
            .build();
    if let Err(err) = result {
        eprintln!("Could not open shortcut window: {err}");
    }
}

fn close_shortcut_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("shortcut") {
        let _ = w.close();
    }
}

// ---------------------------------------------------------------- Ctrl+E + fullscreen pause

/// Ctrl+E is only held while no fullscreen app is in front, so games get the key back.
fn sync_summon_shortcut(app: &AppHandle) {
    let pause = app.state::<AppState>().settings.lock().unwrap().pause_in_fullscreen;
    let should_hold = !(pause && native::is_fullscreen_app_running());
    let handle = app.clone();
    // RegisterHotKey must run on the thread that owns the hotkey window
    let _ = app.run_on_main_thread(move || {
        let gs = handle.global_shortcut();
        let shortcut = summon_shortcut();
        let holding = gs.is_registered(shortcut);
        let result = if should_hold && !holding {
            gs.register(shortcut)
        } else if !should_hold && holding {
            gs.unregister(shortcut)
        } else {
            Ok(())
        };
        if let Err(err) = result {
            eprintln!("Could not update Ctrl+E: {err}");
        }
    });
}

fn start_fullscreen_watch(app: AppHandle) {
    sync_summon_shortcut(&app);
    if !native::fullscreen_detection_supported() {
        return;
    }
    std::thread::spawn(move || loop {
        std::thread::sleep(FULLSCREEN_POLL);
        sync_summon_shortcut(&app);
    });
}

// ---------------------------------------------------------------- commands (former ipcMain handlers)
// Names match the Electron IPC channels so src/index.js runs unchanged.

#[allow(non_snake_case)]
#[tauri::command]
fn getEmojisForSearchString(state: tauri::State<AppState>, arg: Option<String>) -> Vec<Value> {
    let s = state.settings.lock().unwrap();
    state
        .index
        .search(arg.as_deref().unwrap_or(""), &s.recents, &s.text_shortcuts)
}

#[allow(non_snake_case)]
#[tauri::command]
fn getTextShortcuts(state: tauri::State<AppState>) -> Vec<settings::TextShortcut> {
    state.snapshot().text_shortcuts
}

#[allow(non_snake_case)]
#[tauri::command]
fn getLanguage(state: tauri::State<AppState>) -> String {
    state.snapshot().language
}

#[allow(non_snake_case)]
#[tauri::command]
fn getViewStyle(state: tauri::State<AppState>) -> String {
    state.snapshot().view_style
}

#[allow(non_snake_case)]
#[tauri::command]
fn getEmojiStyle(state: tauri::State<AppState>) -> String {
    state.snapshot().emoji_style
}

#[allow(non_snake_case)]
#[tauri::command]
fn selectEmoji(state: tauri::State<AppState>, arg: String) {
    state.update(|s| s.touch_recent(&arg));
}

/// Copy the emoji, hide Geniemoji (focus returns to the previous app), then paste.
///
/// hide_window() reloads the page. If that happens before this command has replied,
/// Tauri's JS sees the IPC request fail and resends it over postMessage, so the emoji
/// would be pasted twice. Reply first; hide + paste on a separate thread.
#[allow(non_snake_case)]
#[tauri::command]
fn typeEmoji(app: AppHandle, arg: String) -> Result<(), String> {
    app.state::<AppState>().inserting.store(true, Ordering::SeqCst);
    if let Err(err) = app.clipboard().write_text(arg) {
        app.state::<AppState>().inserting.store(false, Ordering::SeqCst);
        return Err(err.to_string());
    }
    std::thread::spawn(move || {
        std::thread::sleep(IPC_REPLY_GRACE);
        hide_window(&app);
        std::thread::sleep(PASTE_DELAY);
        if let Err(err) = native::paste() {
            eprintln!("Failed to type emoji: {err}");
        }
        app.state::<AppState>().inserting.store(false, Ordering::SeqCst);
    });
    Ok(())
}

/// Escape. Deferred for the same reason as typeEmoji (hiding reloads the page).
#[allow(non_snake_case)]
#[tauri::command]
fn hideWindow(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(IPC_REPLY_GRACE);
        hide_window(&app);
    });
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveShortcutPayload {
    trigger: String,
    value: String,
    previous_trigger: Option<String>,
}

/// Save from the shortcut editor; replaces the edited entry and any with the same trigger.
#[allow(non_snake_case)]
#[tauri::command]
fn saveTextShortcut(app: AppHandle, arg: SaveShortcutPayload) {
    let trigger = arg.trigger.trim().to_string();
    if trigger.is_empty() || arg.value.trim().is_empty() {
        return;
    }
    let next_key = trigger.to_lowercase();
    let previous_key = arg.previous_trigger.unwrap_or_default().trim().to_lowercase();
    let s = app.state::<AppState>().update(|s| {
        s.text_shortcuts.retain(|item| {
            let key = item.trigger.to_lowercase();
            key != next_key && (previous_key.is_empty() || key != previous_key)
        });
        s.text_shortcuts.push(TextShortcut { trigger, value: arg.value });
        s.text_shortcuts = settings::normalize_text_shortcuts(std::mem::take(&mut s.text_shortcuts));
    });
    refresh_tray_menu(&app, &s);
    close_shortcut_window(&app);
}

#[allow(non_snake_case)]
#[tauri::command]
fn closeShortcutWindow(app: AppHandle) {
    close_shortcut_window(&app);
}

#[allow(non_snake_case)]
#[tauri::command]
fn closeAbout(app: AppHandle) {
    if let Some(w) = app.get_webview_window("about") {
        let _ = w.close();
    }
}

#[allow(non_snake_case)]
#[tauri::command]
fn openUrl(app: AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("only http(s) links are opened".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- app

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed && *shortcut == summon_shortcut() {
                        toggle_window(app);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            getEmojisForSearchString,
            getTextShortcuts,
            getLanguage,
            getViewStyle,
            getEmojiStyle,
            selectEmoji,
            typeEmoji,
            hideWindow,
            saveTextShortcut,
            closeShortcutWindow,
            closeAbout,
            openUrl,
        ])
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let settings_path = config_dir.join("settings.json");
            // Keep settings from builds made before the rename (com.virejdasani.geniemoji)
            if !settings_path.exists() {
                if let Some(old) = config_dir
                    .parent()
                    .map(|p| p.join("com.virejdasani.geniemoji").join("settings.json"))
                    .filter(|p| p.exists())
                {
                    let _ = std::fs::create_dir_all(&config_dir);
                    let _ = std::fs::copy(old, &settings_path);
                }
            }
            let settings = Settings::load(&settings_path);
            settings.save(&settings_path);
            let handle = app.handle().clone();

            TrayIconBuilder::with_id(TRAY_ID)
                .icon(Image::from_bytes(TRAY_ICON)?)
                .tooltip("Crabemoji")
                .menu(&build_tray_menu(&handle, &settings)?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| on_tray_menu(app, event.id().as_ref()))
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_window(tray.app_handle());
                    }
                })
                .build(app)?;

            apply_window_size(&handle, &settings.view_style);
            app.manage(AppState {
                settings: Mutex::new(settings),
                settings_path,
                index: EmojiIndex::load(),
                inserting: AtomicBool::new(false),
            });

            if let Some(w) = main_window(&handle) {
                let app_for_events = handle.clone();
                w.on_window_event(move |event| {
                    #[cfg(debug_assertions)]
                    eprintln!("[window] {event:?}");
                    match event {
                    // Hide when the window loses focus, unless we are pasting
                    // Windows sends a spurious Focused(true) -> Focused(false) pair when the
                    // window is restored and WebView2 takes keyboard focus, so re-check
                    // shortly after instead of hiding on the first blur.
                    WindowEvent::Focused(false) => {
                        let app = app_for_events.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(BLUR_RECHECK);
                            let Some(w) = main_window(&app) else { return };
                            let visible = w.is_visible().unwrap_or(false);
                            let focused = w.is_focused().unwrap_or(false);
                            let inserting = app.state::<AppState>().inserting.load(Ordering::SeqCst);
                            if visible && !focused && !inserting {
                                hide_window(&app);
                            }
                        });
                    }
                    // Alt+F4 hides instead of quitting; the tray's Exit quits
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        hide_window(&app_for_events);
                    }
                    _ => {}
                }});
            }

            start_fullscreen_watch(handle);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Crabemoji");
}
