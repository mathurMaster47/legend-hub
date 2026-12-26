// Legend Hub v2 — fullscreen launcher + app store, zero dependencies.
// Build: rustc -O -C strip=symbols hub.rs -o ~/hub
// Everything is configurable in ~/.config/legend-hub/hub.conf (Ctrl+G).
// Extra apps live in ~/.config/legend-hub/apps.conf (Ctrl+E).
// The store catalog and hub updates come from the GitHub repo in hub.conf.

use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::Command;

static ESCAPE_REQUESTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(unix)]
extern "C" fn escape_handler(_sig: i32) {
    ESCAPE_REQUESTED.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[cfg(unix)]
fn install_escape_handler() {
    extern "C" { fn signal(signum: i32, handler: usize) -> usize; }
    unsafe { signal(10, escape_handler as usize); } // SIGUSR1
}

const VERSION: &str = "3.1.4";
const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const UNDERLINE: &str = "\x1b[4m";

fn colour_code(name: &str) -> &'static str {
    match name.trim().to_ascii_lowercase().as_str() {
        "blue" => "\x1b[38;5;21m",
        "cyan" => "\x1b[1;36m",
        "green" => "\x1b[1;32m",
        "yellow" => "\x1b[1;33m",
        "magenta" => "\x1b[1;35m",
        "red" => "\x1b[1;31m",
        "orange" => "\x1b[38;5;208m",
        "white" => "\x1b[1;37m",
        "grey" | "gray" => "\x1b[38;5;245m",
        "black" => "\x1b[38;5;16m",
        "navy" => "\x1b[38;5;17m",
        "darkgrey" | "darkgray" => "\x1b[38;5;238m",
        "maroon" => "\x1b[38;5;88m",
        "purple" => "\x1b[38;5;129m",
        "pink" => "\x1b[38;5;213m",
        "gold" => "\x1b[38;5;220m",
        "lime" => "\x1b[38;5;118m",
        "teal" => "\x1b[38;5;37m",
        "brown" => "\x1b[38;5;130m",
        "olive" => "\x1b[38;5;100m",
        "silver" => "\x1b[38;5;250m",
        _ => "\x1b[1;37m",
    }
}


const PALETTE: &[&str] = &[
    "black", "navy", "darkgrey", "blue", "cyan", "teal", "green", "lime",
    "yellow", "gold", "orange", "red", "maroon", "magenta", "purple", "pink",
    "brown", "olive", "grey", "silver", "white",
];

fn background_code(name: &str) -> &'static str {
    match name.trim().to_ascii_lowercase().as_str() {
        "navy" => "\x1b[48;5;17m",
        "darkgrey" | "darkgray" => "\x1b[48;5;238m",
        "blue" => "\x1b[48;5;21m",
        "cyan" => "\x1b[48;5;51m",
        "teal" => "\x1b[48;5;37m",
        "green" => "\x1b[48;5;46m",
        "lime" => "\x1b[48;5;118m",
        "yellow" => "\x1b[48;5;226m",
        "gold" => "\x1b[48;5;220m",
        "orange" => "\x1b[48;5;208m",
        "red" => "\x1b[48;5;196m",
        "maroon" => "\x1b[48;5;88m",
        "magenta" => "\x1b[48;5;201m",
        "purple" => "\x1b[48;5;129m",
        "pink" => "\x1b[48;5;213m",
        "brown" => "\x1b[48;5;130m",
        "olive" => "\x1b[48;5;100m",
        "grey" | "gray" => "\x1b[48;5;244m",
        "silver" => "\x1b[48;5;250m",
        "white" => "\x1b[48;5;255m",
        _ => "\x1b[48;5;16m",
    }
}

fn with_background(cfg: &Config, frame: String) -> String {
    let bg = background_code(&cfg.background_colour);
    let frame = if cfg.icon_mode == "nerd" {
        frame
    } else {
        // No Nerd Font (e.g. ChromeOS Terminal): plain ASCII everywhere.
        // icon_mode = ascii uses # for icons, none leaves them blank.
        let icon = if cfg.icon_mode == "none" { ' ' } else { '#' };
        frame.chars().map(|c| match c {
            '\u{e000}'..='\u{10ffff}' if (c as u32) >= 0xe000 => icon,
            '│' | '▌' => '|',
            '─' | '—' => '-',
            '╭' | '╮' | '╰' | '╯' | '├' | '┤' | '┌' | '┐' | '└' | '┘' => '+',
            '›' | '→' => '>',
            '‹' | '←' => '<',
            '↑' => '^',
            '↓' => 'v',
            '✓' => '+',
            '●' => '*',
            '○' => 'o',
            '█' => '#',
            '░' => '.',
            '♛' | '★' => '*',
            '·' => '.',
            '…' => '.',
            other => other,
        }).collect()
    };
    format!("{}{}", bg, frame.replace(RESET, &format!("{}{}", RESET, bg)))
}

fn bg_code(name: &str) -> &'static str {
    match name.trim().to_ascii_lowercase().as_str() {
        "blue" => "\x1b[48;5;21m\x1b[1;37m",
        "cyan" => "\x1b[46m\x1b[1;30m",
        "green" => "\x1b[42m\x1b[1;30m",
        "yellow" => "\x1b[43m\x1b[1;30m",
        "magenta" | "purple" | "pink" => "\x1b[45m\x1b[1;37m",
        "red" => "\x1b[41m\x1b[1;37m",
        "orange" => "\x1b[48;5;208m\x1b[1;30m",
        "grey" | "gray" => "\x1b[48;5;240m\x1b[1;37m",
        _ => "\x1b[48;5;21m\x1b[1;37m",
    }
}

#[derive(Clone)]
struct Config {
    title: String,
    repo_url: String,
    channel: String,
    hide_unavailable: bool,
    show_clock: bool,
    clock_seconds: bool,
    show_date: bool,
    show_weather: bool,
    show_path: bool,
    show_sys: bool,
    show_footer: bool,
    show_icons: bool,
    icon_mode: String,
    show_descriptions: bool,
    show_details: bool,
    padding: usize,
    list_width_percent: usize,
    border_style: String,
    border_colour: String,
    title_colour: String,
    accent_colour: String,
    selected_colour: String,
    sort_apps: String,
    confirm_install: bool,
    update_on_start: bool,
    update_store_on_open: bool,
    editor: String,
    weather_cache: String,
    binary_path: String,
    quit_key: u8,
    store_key: u8,
    update_key: u8,
    search_key: u8,
    show_splash: bool,
    splash_seconds: usize,
    splash_text: String,
    splash_colour: String,
    browser_key: u8,
    edit_key: u8,
    folders_key: u8,
    browser_external_key: u8,
    app_update_key: u8,
    browser_home: String,
    search_engine: String,
    theme: String,
    background_colour: String,
    primary_colour: String,
    secondary_colour: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            title: "LEGEND HUB".into(),
            repo_url: "https://github.com/mathurMaster47/legend-hub.git".into(),
            channel: "main".into(),
            hide_unavailable: true,
            show_clock: true,
            clock_seconds: true,
            show_date: true,
            show_weather: true,
            show_path: true,
            show_sys: true,
            show_footer: true,
            show_icons: true,
            icon_mode: "nerd".into(),
            show_descriptions: true,
            show_details: true,
            padding: 1,
            list_width_percent: 55,
            border_style: "rounded".into(),
            border_colour: "blue".into(),
            title_colour: "yellow".into(),
            accent_colour: "cyan".into(),
            selected_colour: "blue".into(),
            sort_apps: "config".into(),
            confirm_install: true,
            update_on_start: false,
            update_store_on_open: true,
            editor: String::new(),
            weather_cache: "/tmp/weather-bar.txt".into(),
            binary_path: "~/hub".into(),
            quit_key: b'q',
            store_key: b't',
            update_key: b'u',
            search_key: b's',
            show_splash: true,
            splash_seconds: 2,
            splash_text: "legends never die...".into(),
            splash_colour: "yellow".into(),
            browser_key: b'o',
            edit_key: b'r',
            folders_key: b'f',
            browser_external_key: b'x',
            app_update_key: b'r',
            browser_home: "https://html.duckduckgo.com/html/".into(),
            search_engine: "https://html.duckduckgo.com/html/?q=".into(),
            theme: "legend".into(),
            background_colour: "black".into(),
            primary_colour: "yellow".into(),
            secondary_colour: "blue".into(),
        }
    }
}

fn home() -> PathBuf {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default()
}
fn config_dir() -> PathBuf {
    if cfg!(windows) {
        if let Some(appdata) = env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("legend-hub");
        }
    }
    home().join(".config/legend-hub")
}
fn hub_conf_path() -> PathBuf {
    config_dir().join("hub.conf")
}
fn apps_conf_path() -> PathBuf {
    config_dir().join("apps.conf")
}
fn cache_dir() -> PathBuf {
    if cfg!(windows) {
        if let Some(local) = env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("legend-hub");
        }
    }
    home().join(".local/share/legend-hub")
}

/// Which package manager this machine uses. Catalog install commands are
/// written for Debian apt; they are translated at install time so the same
/// catalog works on Fedora, Arch, openSUSE, Alpine, macOS and Windows.
fn package_manager() -> &'static str {
    if cfg!(windows) {
        if which("winget") { return "winget"; }
        if which("choco") { return "choco"; }
        if which("scoop") { return "scoop"; }
        return "winget";
    }
    if cfg!(target_os = "macos") {
        return "brew";
    }
    for pm in ["apt", "dnf", "pacman", "zypper", "apk", "brew"] {
        if which(pm) {
            return pm;
        }
    }
    "apt"
}

/// Package names that differ between distros / macOS / Windows.
fn map_package(pkg: &str, pm: &str) -> String {
    let mapped = match (pkg, pm) {
        ("fd-find", "winget") => "sharkdp.fd",
        ("fd-find", _) => "fd",
        ("emacs-nox", _) => "emacs",
        ("python3", "brew") => "python",
        ("python3", "winget") => "Python.Python.3.12",
        ("nodejs", "brew") => "node",
        ("nodejs", "winget") => "OpenJS.NodeJS",
        ("golang", _) => "go",
        ("p7zip-full", "brew") => "p7zip",
        ("p7zip-full", "winget") => "7zip.7zip",
        ("bind9-dnsutils", "dnf") => "bind-utils",
        ("bind9-dnsutils", _) => "dnsutils",
        ("mtr-tiny", _) => "mtr",
        ("netcat-openbsd", _) => "netcat",
        ("openssh-client", _) => "openssh",
        ("fortune-mod", _) => "fortune",
        ("nethack-console", _) => "nethack",
        ("r-base", "brew") => "r",
        ("neovim", "winget") => "Neovim.Neovim",
        ("vim", "winget") => "vim.vim",
        ("git", "winget") => "Git.Git",
        ("ffmpeg", "winget") => "Gyan.FFmpeg",
        ("yt-dlp", "winget") => "yt-dlp.yt-dlp",
        ("ripgrep", "winget") => "BurntSushi.ripgrep.MSVC",
        ("jq", "winget") => "jqlang.jq",
        ("gh", "winget") => "GitHub.cli",
        ("curl", "winget") => "cURL.cURL",
        ("wget", "winget") => "JernejSimoncic.Wget",
        ("pandoc", "winget") => "JohnMacFarlane.Pandoc",
        ("bat", "winget") => "sharkdp.bat",
        _ => pkg,
    };
    mapped.to_string()
}

/// Translate a catalog install/uninstall command to this machine.
/// Debian form: `sudo apt install -y pkg` / `sudo apt remove -y pkg`.
/// Our own apps (curl a script) become a PowerShell download on Windows.
fn translate_command(command: &str) -> String {
    let pm = package_manager();
    if pm == "apt" {
        return command.to_string();
    }
    let mut out = command.to_string();
    for verb in ["install", "remove"] {
        let needle = format!("sudo apt {} -y ", verb);
        while let Some(pos) = out.find(&needle) {
            let rest = &out[pos + needle.len()..];
            let pkg: String = rest.chars().take_while(|c| !c.is_whitespace() && *c != '&').collect();
            let mapped = map_package(&pkg, pm);
            let replacement = match (pm, verb) {
                ("dnf", "install") => format!("sudo dnf install -y {}", mapped),
                ("dnf", _) => format!("sudo dnf remove -y {}", mapped),
                ("pacman", "install") => format!("sudo pacman -S --noconfirm {}", mapped),
                ("pacman", _) => format!("sudo pacman -R --noconfirm {}", mapped),
                ("zypper", "install") => format!("sudo zypper install -y {}", mapped),
                ("zypper", _) => format!("sudo zypper remove -y {}", mapped),
                ("apk", "install") => format!("sudo apk add {}", mapped),
                ("apk", _) => format!("sudo apk del {}", mapped),
                ("brew", "install") => format!("brew install {}", mapped),
                ("brew", _) => format!("brew uninstall {}", mapped),
                ("winget", "install") => format!("winget install --accept-source-agreements --accept-package-agreements -e --id {}", mapped),
                ("winget", _) => format!("winget uninstall -e --id {}", mapped),
                ("choco", "install") => format!("choco install -y {}", mapped),
                ("choco", _) => format!("choco uninstall -y {}", mapped),
                ("scoop", "install") => format!("scoop install {}", mapped),
                ("scoop", _) => format!("scoop uninstall {}", mapped),
                _ => format!("sudo apt {} -y {}", verb, pkg),
            };
            out = format!("{}{}{}", &out[..pos], replacement, &rest[pkg.len()..]);
        }
    }
    if cfg!(windows) {
        // mkdir -p ~/.local/bin && curl ... -o ~/.local/bin/app && chmod +x ...
        // becomes a PowerShell download of the same script.
        if out.contains("curl -fsSL") && out.contains(".local/bin/") {
            if let Some(url_start) = out.find("https://") {
                let url: String = out[url_start..].chars().take_while(|c| !c.is_whitespace()).collect();
                let name = url.rsplit('/').next().unwrap_or("app").to_string();
                return format!(
                    "powershell -NoProfile -Command \"New-Item -ItemType Directory -Force $HOME/.local/bin | Out-Null; Invoke-WebRequest {} -OutFile $HOME/.local/bin/{}.py\"",
                    url, name
                );
            }
        }
        out = out.replace("rm -f ", "del /f /q ");
    }
    out
}
fn repo_dir() -> PathBuf {
    cache_dir().join("repo")
}

fn expand_home(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        home().join(rest)
    } else {
        PathBuf::from(p)
    }
}

fn parse_bool(v: &str, default: bool) -> bool {
    match v.trim().to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => true,
        "false" | "no" | "off" | "0" => false,
        _ => default,
    }
}

fn load_config() -> Config {
    let mut c = Config::default();
    let Ok(text) = fs::read_to_string(hub_conf_path()) else { return c };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "title" => c.title = v.into(),
            "repo_url" => c.repo_url = v.into(),
            "channel" => c.channel = v.into(),
            "hide_unavailable" => c.hide_unavailable = parse_bool(v, c.hide_unavailable),
            "show_clock" => c.show_clock = parse_bool(v, c.show_clock),
            "clock_seconds" => c.clock_seconds = parse_bool(v, c.clock_seconds),
            "show_date" => c.show_date = parse_bool(v, c.show_date),
            "show_weather" => c.show_weather = parse_bool(v, c.show_weather),
            "show_path" => c.show_path = parse_bool(v, c.show_path),
            "show_sys" => c.show_sys = parse_bool(v, c.show_sys),
            "show_footer" => c.show_footer = parse_bool(v, c.show_footer),
            "show_icons" => c.show_icons = parse_bool(v, c.show_icons),
            "icon_mode" => c.icon_mode = v.to_ascii_lowercase(),
            "show_descriptions" => c.show_descriptions = parse_bool(v, c.show_descriptions),
            "show_details" => c.show_details = parse_bool(v, c.show_details),
            "padding" => c.padding = v.parse().unwrap_or(c.padding).min(8),
            "list_width_percent" => c.list_width_percent = v.parse().unwrap_or(c.list_width_percent).clamp(25, 90),
            "border_style" => c.border_style = v.into(),
            "border_colour" => c.border_colour = v.into(),
            "title_colour" => c.title_colour = v.into(),
            "accent_colour" => c.accent_colour = v.into(),
            "selected_colour" => c.selected_colour = v.into(),
            "sort_apps" => c.sort_apps = v.into(),
            "confirm_install" => c.confirm_install = parse_bool(v, c.confirm_install),
            "update_on_start" => c.update_on_start = parse_bool(v, c.update_on_start),
            "update_store_on_open" => c.update_store_on_open = parse_bool(v, c.update_store_on_open),
            "editor" => c.editor = v.into(),
            "weather_cache" => c.weather_cache = v.into(),
            "binary_path" => c.binary_path = v.into(),
            "quit_key" => c.quit_key = v.as_bytes().first().copied().unwrap_or(b'q'),
            "store_key" => c.store_key = v.as_bytes().first().copied().unwrap_or(b't'),
            "update_key" => c.update_key = v.as_bytes().first().copied().unwrap_or(b'u'),
            "search_key" => c.search_key = v.as_bytes().first().copied().unwrap_or(b's'),
            "show_splash" => c.show_splash = parse_bool(v, c.show_splash),
            "splash_seconds" => c.splash_seconds = v.parse().unwrap_or(c.splash_seconds).min(30),
            "splash_text" => c.splash_text = v.into(),
            "splash_colour" => c.splash_colour = v.into(),
            "browser_key" => c.browser_key = v.as_bytes().first().copied().unwrap_or(b'o'),
            "edit_key" => c.edit_key = v.as_bytes().first().copied().unwrap_or(b'r'),
            "folders_key" => c.folders_key = v.as_bytes().first().copied().unwrap_or(b'f'),
            "browser_external_key" => c.browser_external_key = v.as_bytes().first().copied().unwrap_or(b'x'),
            "app_update_key" => c.app_update_key = v.as_bytes().first().copied().unwrap_or(b'r'),
            "browser_home" => c.browser_home = v.into(),
            "search_engine" => c.search_engine = v.into(),
            "theme" => c.theme = v.into(),
            "background_colour" => c.background_colour = v.into(),
            "primary_colour" => c.primary_colour = v.into(),
            "secondary_colour" => c.secondary_colour = v.into(),
            _ => {}
        }
    }
    apply_theme(&mut c);
    c
}

const THEMES: &[&str] = &["legend", "matrix", "sunset", "ocean", "mono", "royal"];

fn apply_theme(c: &mut Config) {
    // Primary = title/accent/splash. Secondary = border/selected.
    // A preset sets background + primary + secondary; custom uses hub.conf.
    let (bg, primary, secondary, style) = match c.theme.as_str() {
        "matrix" => ("black", "green", "green", "square"),
        "sunset" => ("maroon", "yellow", "orange", "rounded"),
        "ocean" => ("navy", "cyan", "blue", "double"),
        "mono" => ("darkgrey", "white", "grey", "square"),
        "royal" => ("purple", "yellow", "magenta", "double"),
        "custom" => {
            c.title_colour = c.primary_colour.clone();
            c.accent_colour = c.primary_colour.clone();
            c.splash_colour = c.primary_colour.clone();
            c.border_colour = c.secondary_colour.clone();
            c.selected_colour = c.secondary_colour.clone();
            return;
        }
        _ => ("black", "yellow", "blue", "rounded"),
    };
    c.background_colour = bg.into();
    c.primary_colour = primary.into();
    c.secondary_colour = secondary.into();
    c.border_colour = secondary.into();
    c.title_colour = primary.into();
    c.accent_colour = primary.into();
    c.selected_colour = secondary.into();
    c.border_style = style.into();
    c.splash_colour = primary.into();
}

fn save_config_values(values: &[(&str, &str)]) {
    let path = hub_conf_path();
    let _ = fs::create_dir_all(config_dir());
    let existing = fs::read_to_string(&path).unwrap_or_else(|_| DEFAULT_HUB_CONF.to_string());
    let mut lines: Vec<String> = Vec::new();
    let mut done: Vec<&str> = Vec::new();
    for line in existing.lines() {
        let key = line.split('=').next().unwrap_or("").trim();
        if let Some((k, v)) = values.iter().find(|(k, _)| *k == key) {
            lines.push(format!("{} = {}", k, v));
            done.push(k);
        } else {
            lines.push(line.to_string());
        }
    }
    for (k, v) in values {
        if !done.contains(k) {
            lines.push(format!("{} = {}", k, v));
        }
    }
    let _ = fs::write(&path, lines.join("\n") + "\n");
}

const DEFAULT_HUB_CONF: &str = "\
# Legend Hub config — everything is configurable. Ctrl+G opens this file.
# Changes apply when you save and exit the editor.

title = LEGEND HUB
repo_url = https://github.com/mathurMaster47/legend-hub.git
channel = main

# Hide apps that are not installed (like Music) instead of greying them out
hide_unavailable = true

show_clock = true
clock_seconds = true
show_date = true
show_weather = true
show_path = true
show_sys = true
show_footer = true
show_icons = true
# nerd = Nerd Font icons, ascii = # icons for ChromeOS Terminal, none = no icons (Ctrl+N cycles)
icon_mode = nerd
show_descriptions = true
show_details = true

# Layout: padding is spaces inside the border, list width is a percent
padding = 1
list_width_percent = 55
border_style = rounded
border_colour = blue
title_colour = yellow
accent_colour = cyan
selected_colour = blue
sort_apps = config

confirm_install = true
update_on_start = false
update_store_on_open = true
editor =
weather_cache = /tmp/weather-bar.txt
binary_path = ~/hub

quit_key = q
store_key = t
update_key = u
search_key = s

# Splash screen on startup (0 seconds = wait for a keypress)
show_splash = true
splash_seconds = 2
splash_text = legends never die...
splash_colour = yellow

# Built-in text browser
browser_key = o
edit_key = r
folders_key = f
browser_external_key = x
# In the Store, update/reinstall the selected installed app (no uninstall first)
app_update_key = r
browser_home = https://html.duckduckgo.com/html/
search_engine = https://html.duckduckgo.com/html/?q=

# Theme menu: Ctrl+Y — presets, or your own background/primary/secondary
theme = legend
background_colour = black
primary_colour = yellow
secondary_colour = blue
";

#[derive(Clone)]
struct Tool {
    key: u8,
    icon: char,
    colour: String,
    name: String,
    desc: String,
    cmd: String,
    args: Vec<String>,
    pause: bool,
    badge: bool, // made for Legend Hub
    author: String, // community author, empty if official/verified
}

fn tool(key: u8, icon: char, colour: &str, name: &str, desc: &str, cmd: &str, args: &[&str], pause: bool) -> Tool {
    Tool {
        key,
        icon,
        colour: colour.into(),
        name: name.into(),
        desc: desc.into(),
        cmd: cmd.into(),
        args: args.iter().map(|a| a.to_string()).collect(),
        pause,
        badge: false,
        author: String::new(),
    }
}

fn which(cmd: &str) -> bool {
    if cmd.contains('/') {
        return expand_home(cmd).exists();
    }
    match env::var_os("PATH") {
        Some(paths) => env::split_paths(&paths).any(|p| p.join(cmd).exists()),
        None => false,
    }
}

fn first_of(names: &[&'static str]) -> &'static str {
    for n in names {
        if which(n) {
            return n;
        }
    }
    names[names.len() - 1]
}

fn load_custom(tools: &mut Vec<Tool>) {
    let Ok(text) = fs::read_to_string(apps_conf_path()) else { return };
    let palette = ["cyan", "green", "yellow", "magenta", "orange", "red", "white"];
    let mut n = 0;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split('|').map(|s| s.trim()).collect();
        if parts.len() < 4 || parts[0].is_empty() || parts[3].is_empty() {
            continue;
        }
        let mut cmd_parts = parts[3].split_whitespace();
        let Some(cmd) = cmd_parts.next() else { continue };
        let icon = parts
            .get(4)
            .and_then(|h| u32::from_str_radix(h.trim_start_matches("0x"), 16).ok())
            .and_then(char::from_u32)
            .unwrap_or('\u{f013}');
        let colour = parts.get(5).map(|s| s.to_string()).unwrap_or_else(|| palette[n % palette.len()].into());
        let pause = parts.get(6).map(|s| parse_bool(s, false)).unwrap_or(false);
        let badge = parts.get(7).map(|s| *s == "legend").unwrap_or(false);
        let author = parts.get(7).and_then(|s| s.strip_prefix("community:")).unwrap_or("").trim().to_string();
        n += 1;
        let entry = Tool {
            key: parts[0].as_bytes()[0],
            icon,
            colour,
            name: parts[1].into(),
            desc: parts[2].into(),
            cmd: cmd.into(),
            args: cmd_parts.map(|a| a.to_string()).collect(),
            pause,
            badge,
            author,
        };
        if let Some(existing) = tools.iter_mut().find(|t| t.key == entry.key && t.cmd != "__exit") {
            *existing = entry;
        } else {
            tools.push(entry);
        }
    }
}


fn order_conf_path() -> PathBuf { config_dir().join("order.conf") }
fn keys_conf_path() -> PathBuf { config_dir().join("keys.conf") }

/// Reorder + custom keys chosen in the hub's edit mode (press e on Home by default).
/// Saved by app name so they survive catalog updates, no config editing needed.
fn apply_order_and_keys(tools: &mut Vec<Tool>) {
    if let Ok(text) = fs::read_to_string(keys_conf_path()) {
        for line in text.lines() {
            if let Some((name, key)) = line.trim().split_once('=') {
                if let Some(tool) = tools.iter_mut().find(|t| t.name == name.trim()) {
                    if let Some(k) = key.trim().as_bytes().first() {
                        tool.key = *k;
                    }
                }
            }
        }
    }
    if let Ok(text) = fs::read_to_string(order_conf_path()) {
        let order: Vec<String> = text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        tools.sort_by_key(|tool| order.iter().position(|n| n == &tool.name).unwrap_or(usize::MAX));
    }
}

fn save_order_and_keys(tools: &[Tool]) {
    let _ = fs::create_dir_all(config_dir());
    // Keep entries for currently-hidden apps so their order/keys survive.
    let mut order: Vec<String> = tools.iter().map(|t| t.name.clone()).collect();
    if let Ok(old) = fs::read_to_string(order_conf_path()) {
        for name in old.lines().map(|l| l.trim()).filter(|l| !l.is_empty()) {
            if !order.iter().any(|n| n == name) {
                order.push(name.to_string());
            }
        }
    }
    let _ = fs::write(order_conf_path(), order.join("\n") + "\n");
    let mut keys: Vec<String> = tools.iter().map(|t| format!("{}={}", t.name, t.key as char)).collect();
    if let Ok(old) = fs::read_to_string(keys_conf_path()) {
        for line in old.lines().map(|l| l.trim()).filter(|l| !l.is_empty()) {
            let name = line.split('=').next().unwrap_or("").trim();
            if !tools.iter().any(|t| t.name == name) {
                keys.push(line.to_string());
            }
        }
    }
    let _ = fs::write(keys_conf_path(), keys.join("\n") + "\n");
}


/// Existing Home apps installed before the clash fix may still carry a key
/// like `e` that belongs to the hub's own shortcuts. Reassign those (and any
/// duplicates) to a free key automatically and save, so the control bar
/// always wins.
fn fix_key_clashes(cfg: &Config, tools: &mut Vec<Tool>) {
    // Control bar is Ctrl+letter, so plain letters belong to apps.
    // Only j/k movement is reserved.
    let reserved = [b'j', b'k', b'q']; // q is Exit
    let mut used: Vec<u8> = Vec::new();
    let mut changed = false;
    for tool in tools.iter_mut() {
        if tool.cmd == "__exit" {
            tool.key = b'q';
        }
        let own_key = (tool.name == "Browser" && tool.key == cfg.browser_key) || tool.cmd == "__exit";
        if (!own_key && reserved.contains(&tool.key)) || used.contains(&tool.key) {
            for candidate in b"bdhilpvwxz0123456789;,.-=[]\\'`!@#$%^&*()_+{}|:<>?".iter() {
                if !reserved.contains(candidate) && !used.contains(candidate) {
                    tool.key = *candidate;
                    changed = true;
                    break;
                }
            }
        }
        used.push(tool.key);
    }
    if changed {
        save_order_and_keys(tools);
    }
}

/// Remove an app from Home: delete its apps.conf line if it has one, and
/// remember the name in hidden.conf so built-ins stay removed too.
/// The app itself is not uninstalled; re-add it from the Store with `a`.
fn remove_from_home(name: &str) {
    let _ = fs::create_dir_all(config_dir());
    if let Ok(text) = fs::read_to_string(apps_conf_path()) {
        let kept: Vec<&str> = text.lines().filter(|line| {
            let parts: Vec<&str> = line.split('|').map(|s| s.trim()).collect();
            !(parts.len() >= 2 && parts[1] == name)
        }).collect();
        let _ = fs::write(apps_conf_path(), kept.join("\n") + "\n");
    }
    let hidden_path = config_dir().join("hidden.conf");
    let mut names: Vec<String> = fs::read_to_string(&hidden_path).unwrap_or_default()
        .lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    if !names.iter().any(|n| n == name) {
        names.push(name.to_string());
    }
    let _ = fs::write(&hidden_path, names.join("\n") + "\n");
}

fn load_tools(cfg: &Config) -> Vec<Tool> {
    let git_args: &[&str] = if which("lazygit") { &[] } else { &["log", "--oneline", "--graph", "--decorate", "-20"] };
    let mut v = vec![
        tool(b'r', '\u{f07b}', "yellow", "Ranger", "files", "ranger", &[], false),
        tool(b'a', '\u{f0e0}', "cyan", "Aerc", "mail", "aerc", &[], false),
        tool(b'n', '\u{f044}', "green", "Nano", "editor", "nano", &[], false),
        tool(b's', '\u{f120}', "white", "Shell", "shell, exit returns here", if cfg!(windows) { "cmd" } else { "bash" }, if cfg!(windows) { &[] as &[&str] } else { &["-i"] }, false),
        tool(b'b', '\u{f201}', "magenta", "System", "btop / htop / top", first_of(&["btop", "htop", "top"]), &[], false),
        tool(b'g', '\u{f09b}', "orange", "Git", "lazygit, or log", first_of(&["lazygit", "git"]), git_args, false),
        tool(b'c', '\u{f073}', "red", "Calendar", "this month", "cal", &[], true),
        tool(b'm', '\u{f001}', "green", "Music", "cmus / ncspot", first_of(&["cmus", "ncspot"]), &[], false),
        tool(cfg.browser_key, '\u{f268}', "cyan", "Browser", "built-in text web", "__browser", &[], false),
        tool(b'q', '\u{f011}', "red", "Exit", "leave Legend Hub", "__exit", &[], false),
    ];
    load_custom(&mut v);
    // Apps removed from Home with Ctrl+X stay removed.
    if let Ok(hidden) = fs::read_to_string(config_dir().join("hidden.conf")) {
        let names: Vec<String> = hidden.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        v.retain(|tool| tool.cmd == "__exit" || !names.iter().any(|n| n == &tool.name));
    }
    apply_order_and_keys(&mut v);
    fix_key_clashes(cfg, &mut v);
    if cfg.hide_unavailable {
        v.retain(|t| t.cmd.starts_with("__") || which(&t.cmd));
    }
    match cfg.sort_apps.as_str() {
        "name" => v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        "key" => v.sort_by_key(|t| t.key),
        _ => {}
    }
    v
}

// ---------- Store catalog ----------

#[derive(Clone)]
struct StoreApp {
    category: String,
    key: u8,
    name: String,
    desc: String,
    run: String,
    install: String,
    icon: char,
    colour: String,
    pause: bool,
    badge: bool, // made for Legend Hub
    author: String, // community author, empty if official/verified
}

impl StoreApp {
    fn run_cmd(&self) -> &str {
        self.run.split_whitespace().next().unwrap_or("")
    }
    fn installed(&self) -> bool {
        which(self.run_cmd())
    }
}

// Seed catalog used until the repo is cloned; the repo copy then wins.
const SEED_CATALOG: &str = "Games | 1 | nsnake | snake in the terminal | nsnake | sudo apt install -y nsnake | f11b | green | false\nGames | 2 | Bastet | tetris, but evil | bastet | sudo apt install -y bastet | f11b | magenta | false\nGames | 3 | Greed | eat numbers, don't trap yourself | greed | sudo apt install -y greed | f11b | yellow | false\nGames | 4 | Moon Buggy | jump the craters | moon-buggy | sudo apt install -y moon-buggy | f135 | cyan | false\nGames | 5 | Pacman | console pacman | pacman4console | sudo apt install -y pacman4console | f11b | yellow | false\nGames | 6 | Nudoku | sudoku | nudoku | sudo apt install -y nudoku | f11b | white | false\nGames | 7 | Vitetris | clean tetris | vitetris | sudo apt install -y vitetris | f11b | red | false\nFiles | f | fzf | fuzzy finder for everything | fzf | sudo apt install -y fzf | f002 | cyan | false\nFiles | d | ncdu | find what ate your disk | ncdu | sudo apt install -y ncdu | f07b | orange | false\nFiles | l | lf | fast file manager | lf | sudo apt install -y lf | f07b | green | false\nFiles | e | tree | folder tree view | tree | sudo apt install -y tree | f07b | white | true\nInternet | w | Newsboat | RSS reader | newsboat | sudo apt install -y newsboat | f09e | orange | false\nInternet | b | w3m | web browser in terminal | w3m | sudo apt install -y w3m | f268 | cyan | false\nInternet | y | Browsh | real Firefox browser in terminal, JS+images | browsh | sudo apt install -y firefox-esr && curl -L -o /tmp/browsh.deb https://github.com/browsh-org/browsh/releases/download/v1.8.2/browsh_1.8.2_linux_amd64.deb && sudo apt install -y /tmp/browsh.deb | f268 | orange | false\nInternet | i | HTTPie | friendly HTTP client | http | sudo apt install -y httpie | f0c2 | green | true\nMusic | a | cmus | music player | cmus | sudo apt install -y cmus | f001 | green | false\nMusic | v | mpv | play anything | mpv | sudo apt install -y mpv | f04b | magenta | false\nMusic | g | cava | audio visualiser | cava | sudo apt install -y cava | f001 | cyan | false\nSystem | ' | btop | beautiful system monitor | btop | sudo apt install -y btop | f201 | magenta | false\nSystem | \\ | htop | classic system monitor | htop | sudo apt install -y htop | f201 | green | false\nSystem | p | fastfetch | system info, fast | fastfetch | sudo apt install -y fastfetch | f17c | cyan | true\nDev | r | lazygit | git UI | lazygit | sudo apt install -y lazygit | f09b | orange | false\nDev | s | jq | JSON wrangler | jq | sudo apt install -y jq | f121 | yellow | true\nDev | t | micro | modern editor | micro | sudo apt install -y micro | f044 | cyan | false\nDev | u | helix | modal editor | hx | sudo apt install -y helix | f044 | magenta | false\nFun | x | cmatrix | matrix rain | cmatrix | sudo apt install -y cmatrix | f120 | green | false\nFun | 8 | sl | steam train typo joke | sl | sudo apt install -y sl | f238 | white | false\nFun | # | cowsay | cow says things | cowsay legend | sudo apt install -y cowsay | f0c8 | yellow | true\nFun | z | figlet | big ASCII text | figlet LEGEND | sudo apt install -y figlet | f031 | orange | true\nChat | h | WeeChat | IRC client | weechat | sudo apt install -y weechat | f086 | cyan | false\nChat | 9 | irssi | IRC client | irssi | sudo apt install -y irssi | f086 | white | false\nProductivity | m | Focus Timer | pomodoro timer, made for Legend Hub | ~/.local/bin/legend-focus | mkdir -p ~/.local/bin && curl -fsSL https://raw.githubusercontent.com/mathurMaster47/legend-hub/main/apps/legend-focus -o ~/.local/bin/legend-focus && chmod +x ~/.local/bin/legend-focus | f017 | red | false | legend\nProductivity | n | Typing Test | how fast are your fingers, made for Legend Hub | ~/.local/bin/legend-typing | mkdir -p ~/.local/bin && curl -fsSL https://raw.githubusercontent.com/mathurMaster47/legend-hub/main/apps/legend-typing -o ~/.local/bin/legend-typing && chmod +x ~/.local/bin/legend-typing | f11c | cyan | false | legend\nProductivity | c | Quick Notes | tiny notes, made for Legend Hub | ~/.local/bin/legend-notes | mkdir -p ~/.local/bin && curl -fsSL https://raw.githubusercontent.com/mathurMaster47/legend-hub/main/apps/legend-notes -o ~/.local/bin/legend-notes && chmod +x ~/.local/bin/legend-notes | f249 | yellow | false | legend\nProductivity | 0 | Weather | Hounslow weather, made for Legend Hub | ~/.local/bin/legend-weather | mkdir -p ~/.local/bin && curl -fsSL https://raw.githubusercontent.com/mathurMaster47/legend-hub/main/apps/legend-weather -o ~/.local/bin/legend-weather && chmod +x ~/.local/bin/legend-weather | f0c2 | blue | false | legend\nFun | ; | tty-clock | big terminal clock | tty-clock | sudo apt install -y tty-clock | f017 | green | false\nFun | , | Asciiquarium | fish tank in your terminal | asciiquarium | sudo apt install -y asciiquarium | f0c2 | cyan | false\nFun | . | Nyan Cat | nyan nyan nyan | nyancat | sudo apt install -y nyancat | f005 | magenta | false\nProductivity | / | Calcurse | calendar and todo | calcurse | sudo apt install -y calcurse | f073 | orange | false\nProductivity | - | Taskwarrior | serious todo list | task | sudo apt install -y taskwarrior | f0ae | white | true\nDev | = | Tig | git history browser | tig | sudo apt install -y tig | f09b | green | false\nFiles | [ | Legend Images | real images in the terminal, made for Legend Hub | ~/.local/bin/legend-images | sudo apt install -y chafa && mkdir -p ~/.local/bin && curl -fsSL https://raw.githubusercontent.com/mathurMaster47/legend-hub/main/apps/legend-images -o ~/.local/bin/legend-images && chmod +x ~/.local/bin/legend-images | f03e | magenta | false | legend\nFiles | a | nnn | fast file manager | nnn | sudo apt install -y nnn | f07b | cyan | false\nFiles | b | vifm | vi file manager | vifm | sudo apt install -y vifm | f07b | green | false\nFiles | c | mc | midnight commander | mc | sudo apt install -y mc | f07b | yellow | false\nFiles | d | ranger | file manager with previews | ranger | sudo apt install -y ranger | f07b | magenta | false\nFiles | e | duf | disk free pretty | duf | sudo apt install -y duf | f07b | orange | true\nFiles | f | fd | fast find | fdfind | sudo apt install -y fd-find | f07b | white | true\nFiles | g | rg | fast grep | rg | sudo apt install -y ripgrep | f07b | blue | true\nFiles | h | bat | cat with highlighting | batcat | sudo apt install -y bat | f07b | red | true\nFiles | i | zoxide | smart cd | zoxide | sudo apt install -y zoxide | f07b | cyan | true\nFiles | l | trash-cli | safe delete | trash | sudo apt install -y trash-cli | f07b | green | true\nFiles | m | rename | batch rename | rename | sudo apt install -y rename | f07b | yellow | true\nFiles | n | 7-zip | 7-zip archives | 7z | sudo apt install -y p7zip-full | f07b | magenta | true\nFiles | o | zip | zip archives | zip | sudo apt install -y zip | f07b | orange | true\nFiles | p | unzip | unzip archives | unzip | sudo apt install -y unzip | f07b | white | true\nFiles | q | atool | archive manager | atool | sudo apt install -y atool | f07b | blue | true\nFiles | r | archivemount | mount archives | archivemount | sudo apt install -y archivemount | f07b | red | true\nFiles | s | sshfs | mount ssh folders | sshfs | sudo apt install -y sshfs | f07b | cyan | true\nFiles | t | rclone | cloud sync | rclone | sudo apt install -y rclone | f07b | green | true\nFiles | u | rsync | sync folders | rsync | sudo apt install -y rsync | f07b | yellow | true\nFiles | v | syncthing | peer sync | syncthing | sudo apt install -y syncthing | f07b | magenta | true\nDev | w | vim | editor | vim | sudo apt install -y vim | f121 | orange | false\nDev | x | nvim | modern vim | nvim | sudo apt install -y neovim | f121 | white | false\nDev | y | emacs | emacs terminal | emacs | sudo apt install -y emacs-nox | f121 | blue | false\nDev | z | nano | simple editor | nano | sudo apt install -y nano | f121 | red | false\nDev | 0 | kak | modal editor | kak | sudo apt install -y kakoune | f121 | cyan | false\nDev | 1 | vis | vi-like editor | vis | sudo apt install -y vis | f121 | green | false\nDev | 2 | gh | github cli | gh | sudo apt install -y gh | f121 | yellow | true\nDev | 3 | glab | gitlab cli | glab | sudo apt install -y glab | f121 | magenta | true\nDev | 4 | yq | yaml json | yq | sudo apt install -y yq | f121 | orange | true\nDev | 5 | Miller | csv json data | mlr | sudo apt install -y miller | f121 | white | true\nDev | 6 | csvkit | csv tools | csvstat | sudo apt install -y csvkit | f121 | blue | true\nDev | 7 | VisiData | spreadsheet tui | vd | sudo apt install -y visidata | f121 | red | true\nDev | 8 | sqlite3 | sqlite database | sqlite3 | sudo apt install -y sqlite3 | f121 | cyan | true\nDev | 9 | pgcli | postgres cli | pgcli | sudo apt install -y pgcli | f121 | green | true\nDev | ; | mycli | mysql cli | mycli | sudo apt install -y mycli | f121 | yellow | true\nDev | , | litecli | sqlite cli | litecli | sudo apt install -y litecli | f121 | magenta | true\nDev | . | python3 | python repl | python3 | sudo apt install -y python3 | f121 | orange | true\nDev | - | ipython3 | better python | ipython3 | sudo apt install -y ipython3 | f121 | white | true\nDev | = | node | javascript runtime | node | sudo apt install -y nodejs | f121 | blue | true\nDev | [ | go | go language | go | sudo apt install -y golang | f121 | red | true\nDev | ] | cargo | rust build | cargo | sudo apt install -y cargo | f121 | cyan | true\nDev | \\ | gcc | c compiler | gcc | sudo apt install -y gcc | f121 | green | true\nDev | ' | gdb | debugger | gdb | sudo apt install -y gdb | f121 | yellow | true\nDev | ` | valgrind | memory checker | valgrind | sudo apt install -y valgrind | f121 | magenta | true\nDev | ! | strace | trace syscalls | strace | sudo apt install -y strace | f121 | orange | true\nDev | @ | ltrace | trace library calls | ltrace | sudo apt install -y ltrace | f121 | white | true\nDev | # | hyperfine | benchmark commands | hyperfine | sudo apt install -y hyperfine | f121 | blue | true\nDev | $ | tokei | count code lines | tokei | sudo apt install -y tokei | f121 | red | true\nDev | % | cloc | count code | cloc | sudo apt install -y cloc | f121 | cyan | true\nDev | ^ | shellcheck | shell linter | shellcheck | sudo apt install -y shellcheck | f121 | green | true\nDev | & | shfmt | shell formatter | shfmt | sudo apt install -y shfmt | f121 | yellow | true\nDev | * | make | build tool | make | sudo apt install -y make | f121 | magenta | true\nDev | ( | cmake | build system | cmake | sudo apt install -y cmake | f121 | orange | true\nDev | ) | just | command runner | just | sudo apt install -y just | f121 | white | true\nDev | _ | direnv | per-folder env | direnv | sudo apt install -y direnv | f121 | blue | true\nSystem | + | glances | system overview | glances | sudo apt install -y glances | f201 | red | false\nSystem | { | atop | advanced monitor | atop | sudo apt install -y atop | f201 | cyan | false\nSystem | } | iotop | disk io monitor | iotop | sudo apt install -y iotop | f201 | green | false\nSystem | % | iftop | network monitor | iftop | sudo apt install -y iftop | f201 | yellow | false\nSystem | : | nload | network load | nload | sudo apt install -y nload | f201 | magenta | false\nSystem | < | vnstat | traffic stats | vnstat | sudo apt install -y vnstat | f201 | orange | true\nSystem | > | lsof | open files | lsof | sudo apt install -y lsof | f201 | white | true\nSystem | ? | inxi | hardware info | inxi | sudo apt install -y inxi | f201 | blue | true\nSystem | / | hwinfo | hardware probe | hwinfo | sudo apt install -y hwinfo | f201 | red | true\nSystem | a | lm-sensors | temperatures | sensors | sudo apt install -y lm-sensors | f201 | cyan | true\nSystem | b | powertop | power usage | powertop | sudo apt install -y powertop | f201 | green | true\nSystem | c | TLP | laptop power | tlp-stat | sudo apt install -y tlp | f201 | yellow | true\nSystem | d | smartmontools | disk health | smartctl | sudo apt install -y smartmontools | f201 | magenta | true\nInternet | e | curl | http client | curl | sudo apt install -y curl | f0ac | orange | true\nInternet | f | wget | downloader | wget | sudo apt install -y wget | f0ac | white | true\nInternet | g | aria2c | fast downloader | aria2c | sudo apt install -y aria2 | f0ac | blue | true\nInternet | h | yt-dlp | video downloader | yt-dlp | sudo apt install -y yt-dlp | f0ac | red | true\nInternet | i | lynx | text browser | lynx | sudo apt install -y lynx | f0ac | cyan | false\nInternet | l | links2 | browser images | links2 | sudo apt install -y links2 | f0ac | green | false\nInternet | m | elinks | text browser | elinks | sudo apt install -y elinks | f0ac | yellow | false\nInternet | o | dig (DNS) | dns tools | dig | sudo apt install -y bind9-dnsutils | f0ac | orange | true\nInternet | p | mtr | traceroute ping | mtr | sudo apt install -y mtr-tiny | f0ac | white | true\nInternet | q | traceroute | trace route | traceroute | sudo apt install -y traceroute | f0ac | blue | true\nNetwork | r | nmap | network scanner | nmap | sudo apt install -y nmap | f0e8 | red | true\nNetwork | s | masscan | fast scanner | masscan | sudo apt install -y masscan | f0e8 | cyan | true\nNetwork | t | tcpdump | packet capture | tcpdump | sudo apt install -y tcpdump | f0e8 | green | true\nNetwork | u | tshark | wireshark cli | tshark | sudo apt install -y tshark | f0e8 | yellow | true\nNetwork | v | iperf3 | speed test lan | iperf3 | sudo apt install -y iperf3 | f0e8 | magenta | true\nNetwork | w | speedtest | internet speed | speedtest | sudo apt install -y speedtest-cli | f0e8 | orange | true\nNetwork | x | netcat | netcat | nc | sudo apt install -y netcat-openbsd | f0e8 | white | true\nNetwork | y | socat | socket relay | socat | sudo apt install -y socat | f0e8 | blue | true\nNetwork | z | mosh | mobile shell | mosh | sudo apt install -y mosh | f0e8 | red | true\nNetwork | 0 | ssh | ssh client | ssh | sudo apt install -y openssh-client | f0e8 | cyan | true\nNetwork | 1 | WireGuard | wireguard | wg | sudo apt install -y wireguard-tools | f0e8 | green | true\nNetwork | 2 | openvpn | vpn | openvpn | sudo apt install -y openvpn | f0e8 | yellow | true\nNetwork | 3 | tor | tor | tor | sudo apt install -y tor | f0e8 | magenta | true\nNetwork | 4 | proxychains4 | proxy chains | proxychains4 | sudo apt install -y proxychains4 | f0e8 | orange | true\nMusic | 5 | mpd | music daemon | mpd | sudo apt install -y mpd | f001 | white | true\nMusic | 6 | ncmpcpp | mpd client | ncmpcpp | sudo apt install -y ncmpcpp | f001 | blue | false\nMusic | 7 | moc | music on console | mocp | sudo apt install -y moc | f001 | red | false\nMedia | 8 | ffmpeg | convert media | ffmpeg | sudo apt install -y ffmpeg | f03e | cyan | true\nMedia | 9 | sox | audio tools | sox | sudo apt install -y sox | f03e | green | true\nMusic | ; | pulsemixer | volume mixer | pulsemixer | sudo apt install -y pulsemixer | f001 | yellow | false\nMusic | , | alsamixer | alsa mixer | alsamixer | sudo apt install -y alsa-utils | f001 | magenta | false\nMedia | . | chafa | images terminal | chafa | sudo apt install -y chafa | f03e | orange | true\nMedia | - | timg | image video terminal | timg | sudo apt install -y timg | f03e | white | true\nMedia | = | jp2a | ascii images | jp2a | sudo apt install -y jp2a | f03e | blue | true\nMedia | [ | fim | framebuffer images | fim | sudo apt install -y fim | f03e | red | true\nMedia | ] | ImageMagick | image convert | magick | sudo apt install -y imagemagick | f03e | cyan | true\nMedia | \\ | gifsicle | gif tools | gifsicle | sudo apt install -y gifsicle | f03e | green | true\nMedia | ' | streamlink | stream to player | streamlink | sudo apt install -y streamlink | f03e | yellow | true\nChat | ` | mutt | email client | mutt | sudo apt install -y mutt | f086 | magenta | false\nChat | ! | neomutt | email client | neomutt | sudo apt install -y neomutt | f086 | orange | false\nChat | @ | aerc | email tui | aerc | sudo apt install -y aerc | f086 | white | false\nChat | # | alpine | email client | alpine | sudo apt install -y alpine | f086 | blue | false\nProductivity | % | khal | calendar | khal | sudo apt install -y khal | f0ae | cyan | false\nProductivity | ^ | khard | contacts | khard | sudo apt install -y khard | f0ae | green | true\nProductivity | & | vdirsyncer | sync calendar | vdirsyncer | sudo apt install -y vdirsyncer | f0ae | yellow | true\nProductivity | * | ledger | accounting | ledger | sudo apt install -y ledger | f0ae | magenta | true\nProductivity | ( | hledger | accounting | hledger | sudo apt install -y hledger | f0ae | orange | true\nProductivity | ) | pandoc | document convert | pandoc | sudo apt install -y pandoc | f0ae | white | true\nSecurity | _ | pass | password store | pass | sudo apt install -y pass | f023 | blue | true\nSecurity | + | gpg | encryption | gpg | sudo apt install -y gnupg | f023 | red | true\nSecurity | { | age | file encryption | age | sudo apt install -y age | f023 | cyan | true\nSecurity | } | ClamAV | antivirus | clamscan | sudo apt install -y clamav | f023 | green | true\nSecurity | : | lynis | security audit | lynis | sudo apt install -y lynis | f023 | magenta | true\nSecurity | < | fail2ban | ban attackers | fail2ban-client | sudo apt install -y fail2ban | f023 | orange | true\nSecurity | > | ufw | firewall | ufw | sudo apt install -y ufw | f023 | white | true\nSecurity | ? | john | password cracker | john | sudo apt install -y john | f023 | blue | true\nSecurity | / | hashcat | hash cracker | hashcat | sudo apt install -y hashcat | f023 | red | true\nSecurity | a | hydra | login cracker | hydra | sudo apt install -y hydra | f023 | cyan | true\nSecurity | b | sqlmap | sql injection | sqlmap | sudo apt install -y sqlmap | f023 | green | true\nSecurity | c | nikto | web scanner | nikto | sudo apt install -y nikto | f023 | yellow | true\nSecurity | d | gobuster | directory brute | gobuster | sudo apt install -y gobuster | f023 | magenta | true\nSecurity | e | ffuf | web fuzzer | ffuf | sudo apt install -y ffuf | f023 | orange | true\nGames | f | moon-buggy | jump craters | moon-buggy | sudo apt install -y moon-buggy | f11b | white | true\nGames | g | ninvaders | space invaders | ninvaders | sudo apt install -y ninvaders | f11b | blue | true\nGames | h | BSD games | classic games | tetris-bsd | sudo apt install -y bsdgames | f11b | red | true\nGames | i | crawl | dungeon crawl | crawl | sudo apt install -y crawl | f11b | cyan | false\nGames | l | nethack | roguelike | nethack | sudo apt install -y nethack-console | f11b | green | false\nGames | m | angband | roguelike | angband | sudo apt install -y angband | f11b | yellow | false\nGames | n | cataclysm | survival roguelike | cataclysm | sudo apt install -y cataclysm-dda-curses | f11b | magenta | false\nGames | o | moria | roguelike | moria | sudo apt install -y moria | f11b | orange | false\nGames | p | robotfindskitten | zen game | robotfindskitten | sudo apt install -y robotfindskitten | f11b | white | true\nFun | q | toilet | colour big text | toilet | sudo apt install -y toilet | f005 | blue | true\nFun | r | lolcat | rainbow text | lolcat | sudo apt install -y lolcat | f005 | red | true\nFun | s | nyancat | nyan | nyancat | sudo apt install -y nyancat | f005 | cyan | true\nFun | t | hollywood | hacker screen | hollywood | sudo apt install -y hollywood | f005 | green | true\nFun | u | fortune | fortunes | fortune | sudo apt install -y fortune-mod | f005 | yellow | true\nFun | v | xcowsay | desktop cow | xcowsay | sudo apt install -y xcowsay | f005 | magenta | true\nFun | w | eSpeak | text to speech | espeak-ng | sudo apt install -y espeak-ng | f005 | orange | true\nFun | x | festival | speech synth | festival | sudo apt install -y festival | f005 | white | true\nScience | y | octave | maths matlab-like | octave | sudo apt install -y octave | f0c3 | blue | true\nScience | z | gnuplot | plotting | gnuplot | sudo apt install -y gnuplot | f0c3 | red | true\nScience | 0 | maxima | symbolic maths | maxima | sudo apt install -y maxima | f0c3 | cyan | true\nScience | 1 | gap | algebra | gap | sudo apt install -y gap | f0c3 | green | true\nScience | 2 | R stats | statistics | R | sudo apt install -y r-base | f0c3 | yellow | true\nScience | 3 | gpredict | satellite tracker | gpredict | sudo apt install -y gpredict | f0c3 | magenta | true\nGames | 4 | Freesweep | minesweeper in the terminal | freesweep | sudo apt install -y freesweep | f11b | cyan | false\nGames | 5 | tty-solitaire | solitaire cards in the terminal | ttysolitaire | sudo apt install -y tty-solitaire | f11b | red | false\nDev | 6 | git-delta | beautiful git diffs | delta --help | sudo apt install -y git-delta | f09b | orange | true\nInternet | 7 | ddgr | search DuckDuckGo from the terminal | ddgr | sudo apt install -y ddgr | f002 | green | false\nScience | 8 | GNU Units | convert almost any unit | units | sudo apt install -y units | f0c3 | blue | false\nChat | 9 | Profanity | XMPP chat client | profanity | sudo apt install -y profanity | f086 | magenta | false\nFun | 0 | Legend Dice | dice roller and coin flip, made for Legend Hub | ~/.local/bin/legend-dice | mkdir -p ~/.local/bin && curl -fsSL https://raw.githubusercontent.com/mathurMaster47/legend-hub/main/apps/legend-dice -o ~/.local/bin/legend-dice && chmod +x ~/.local/bin/legend-dice | f522 | yellow | false | legend\nProductivity | - | Legend Stopwatch | simple stopwatch, made for Legend Hub | ~/.local/bin/legend-stopwatch | mkdir -p ~/.local/bin && curl -fsSL https://raw.githubusercontent.com/mathurMaster47/legend-hub/main/apps/legend-stopwatch -o ~/.local/bin/legend-stopwatch && chmod +x ~/.local/bin/legend-stopwatch | f017 | cyan | false | legend\nSecurity | = | Legend Password | strong password generator, made for Legend Hub | ~/.local/bin/legend-password | mkdir -p ~/.local/bin && curl -fsSL https://raw.githubusercontent.com/mathurMaster47/legend-hub/main/apps/legend-password -o ~/.local/bin/legend-password && chmod +x ~/.local/bin/legend-password | f023 | green | false | legend\nScience | [ | Legend Convert | quick unit converter, made for Legend Hub | ~/.local/bin/legend-convert | mkdir -p ~/.local/bin && curl -fsSL https://raw.githubusercontent.com/mathurMaster47/legend-hub/main/apps/legend-convert -o ~/.local/bin/legend-convert && chmod +x ~/.local/bin/legend-convert | f0ec | orange | false | legend\n";

fn badge_chip() -> String {
    format!("{} ★ MADE FOR LEGEND HUB {}", bg_code("yellow"), RESET)
}

fn unverified_chip(author: &str) -> String {
    format!("{} ⚠ NOT VERIFIED · by {} {}", bg_code("orange"), author, RESET)
}

fn parse_catalog(text: &str) -> Vec<StoreApp> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let p: Vec<&str> = line.split('|').map(|s| s.trim()).collect();
        if p.len() < 6 || p[1].is_empty() {
            continue;
        }
        out.push(StoreApp {
            category: p[0].into(),
            key: p[1].as_bytes()[0],
            name: p[2].into(),
            desc: p[3].into(),
            run: p[4].into(),
            install: p[5].into(),
            icon: p.get(6).and_then(|h| u32::from_str_radix(h.trim_start_matches("0x"), 16).ok()).and_then(char::from_u32).unwrap_or('\u{f013}'),
            colour: p.get(7).map(|s| s.to_string()).unwrap_or_else(|| "white".into()),
            pause: p.get(8).map(|s| parse_bool(s, false)).unwrap_or(false),
            badge: p.get(9).map(|s| *s == "legend").unwrap_or(false),
            author: p.get(9).and_then(|s| s.strip_prefix("community:")).unwrap_or("").trim().to_string(),
        });
    }
    out
}

fn load_catalog() -> Vec<StoreApp> {
    let repo_catalog = repo_dir().join("catalog.conf");
    if let Ok(text) = fs::read_to_string(&repo_catalog) {
        let apps = parse_catalog(&text);
        if !apps.is_empty() {
            return apps;
        }
    }
    parse_catalog(SEED_CATALOG)
}

fn categories(apps: &[StoreApp]) -> Vec<String> {
    let mut cats: Vec<String> = Vec::new();
    for a in apps {
        if !cats.contains(&a.category) {
            cats.push(a.category.clone());
        }
    }
    cats
}

// ---------- Terminal helpers ----------

fn stty(args: &[&str]) {
    if cfg!(windows) {
        return; // Windows console: raw mode is handled by the terminal host
    }
    let flag = if cfg!(target_os = "macos") { "-f" } else { "-F" };
    let _ = Command::new("stty").arg(flag).arg("/dev/tty").args(args).status();
}

fn term_size() -> (usize, usize) {
    if let (Ok(c), Ok(r)) = (env::var("COLUMNS"), env::var("LINES")) {
        if let (Ok(cols), Ok(rows)) = (c.parse::<usize>(), r.parse::<usize>()) {
            if rows > 5 && cols > 30 {
                return (rows, cols);
            }
        }
    }
    let flag = if cfg!(target_os = "macos") { "-f" } else { "-F" };
    if let Ok(out) = Command::new("stty").arg(flag).arg("/dev/tty").arg("size").output() {
        let s = String::from_utf8_lossy(&out.stdout);
        let mut it = s.split_whitespace();
        if let (Some(r), Some(c)) = (it.next(), it.next()) {
            if let (Ok(r), Ok(c)) = (r.parse::<usize>(), c.parse::<usize>()) {
                if r > 5 && c > 30 {
                    return (r, c);
                }
            }
        }
    }
    (24, 80)
}

fn clock(cfg: &Config) -> (String, String) {
    if cfg!(windows) {
        let fmt = if cfg.clock_seconds { "HH:mm:ss|ddd dd MMM yyyy" } else { "HH:mm|ddd dd MMM yyyy" };
        if let Ok(out) = Command::new("powershell")
            .args(["-NoProfile", "-Command", &format!("Get-Date -Format '{}'", fmt)])
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if let Some((t, d)) = s.split_once('|') {
                return (t.into(), d.into());
            }
        }
        return ("--:--".into(), String::new());
    }
    let fmt = if cfg.clock_seconds { "+%H:%M:%S|%a %d %b %Y" } else { "+%H:%M|%a %d %b %Y" };
    if let Ok(out) = Command::new("date").arg(fmt).output() {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if let Some((t, d)) = s.split_once('|') {
            return (t.into(), d.into());
        }
    }
    ("--:--".into(), String::new())
}

fn weather(cfg: &Config) -> String {
    fs::read_to_string(expand_home(&cfg.weather_cache))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn sys_lines() -> Vec<String> {
    let mut lines = Vec::new();
    if let Ok(mem) = fs::read_to_string("/proc/meminfo") {
        let mut total = 0f64;
        let mut avail = 0f64;
        for line in mem.lines() {
            if let Some(r) = line.strip_prefix("MemTotal:") {
                total = r.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
            }
            if let Some(r) = line.strip_prefix("MemAvailable:") {
                avail = r.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
            }
        }
        if total > 0.0 {
            lines.push(format!("RAM  {:.1} / {:.1} GB used", (total - avail) / 1_048_576.0, total / 1_048_576.0));
        }
    }
    if let Ok(up) = fs::read_to_string("/proc/uptime") {
        if let Some(secs) = up.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()) {
            let s = secs as u64;
            lines.push(format!("Up   {}h {:02}m", s / 3600, (s % 3600) / 60));
        }
    }
    if let Ok(load) = fs::read_to_string("/proc/loadavg") {
        let parts: Vec<&str> = load.split_whitespace().take(3).collect();
        if !parts.is_empty() {
            lines.push(format!("Load {}", parts.join(" ")));
        }
    }
    if let Ok(out) = Command::new("df").args(["-h", "--output=avail,size", "/"]).output() {
        let s = String::from_utf8_lossy(&out.stdout);
        if let Some(row) = s.lines().nth(1) {
            let p: Vec<&str> = row.split_whitespace().collect();
            if p.len() == 2 {
                lines.push(format!("Disk {} free of {}", p[0], p[1]));
            }
        }
    }
    lines
}

fn visible_len(s: &str) -> usize {
    let mut n = 0;
    let mut esc = false;
    for ch in s.chars() {
        if esc {
            if ch.is_ascii_alphabetic() {
                esc = false;
            }
        } else if ch == '\x1b' {
            esc = true;
        } else {
            n += 1;
        }
    }
    n
}

fn pad_to(s: String, width: usize) -> String {
    let len = visible_len(&s);
    if len >= width {
        // Hard-truncate plain overflow by chars (ANSI-aware enough for our rows).
        let mut out = String::new();
        let mut count = 0;
        let mut esc = false;
        for ch in s.chars() {
            if esc {
                out.push(ch);
                if ch.is_ascii_alphabetic() {
                    esc = false;
                }
            } else if ch == '\x1b' {
                esc = true;
                out.push(ch);
            } else if count < width {
                out.push(ch);
                count += 1;
            }
        }
        out.push_str(RESET);
        out
    } else {
        format!("{}{}", s, " ".repeat(width - len))
    }
}

fn truncate(s: &str, width: usize) -> String {
    if s.chars().count() <= width {
        s.to_string()
    } else if width > 1 {
        format!("{}…", s.chars().take(width - 1).collect::<String>())
    } else {
        String::new()
    }
}

struct Borders {
    tl: &'static str,
    tr: &'static str,
    bl: &'static str,
    br: &'static str,
    h: &'static str,
    v: &'static str,
    ml: &'static str,
    mr: &'static str,
}

fn borders(style: &str) -> Borders {
    match style {
        "square" => Borders { tl: "┌", tr: "┐", bl: "└", br: "┘", h: "─", v: "│", ml: "├", mr: "┤" },
        "double" => Borders { tl: "╔", tr: "╗", bl: "╚", br: "╝", h: "═", v: "║", ml: "╠", mr: "╣" },
        "none" => Borders { tl: " ", tr: " ", bl: " ", br: " ", h: " ", v: " ", ml: " ", mr: " " },
        _ => Borders { tl: "╭", tr: "╮", bl: "╰", br: "╯", h: "─", v: "│", ml: "├", mr: "┤" },
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Screen {
    Home,
    Store,
    Browser,
    Folders,
    Theme,
    Developer,
}

struct State {
    screen: Screen,
    sel: usize,
    cat_sel: usize,
    store_sel: usize,
    status: String,
    search: Option<String>,
    confirm: Option<String>, // prompt text; action stored separately
    confirm_action: Option<ConfirmAction>,
    browser_url: String,
    browser_lines: Vec<String>,
    browser_links: Vec<(String, String)>,
    browser_scroll: usize,
    browser_history: Vec<String>,
    browser_input: Option<String>,
    edit_mode: bool,
    assign_key: bool,
    folder_sel: usize,
    folder_input: Option<String>,
    theme_row: usize,
    theme_backup: Option<Config>,
}

#[derive(Clone)]
enum ConfirmAction {
    Install(StoreApp),
    UpdateApp(StoreApp),
    Uninstall(StoreApp),
    SelfUpdate,
}

fn filtered_tools<'a>(tools: &'a [Tool], search: &Option<String>) -> Vec<&'a Tool> {
    match search {
        Some(q) if !q.is_empty() => {
            let q = q.trim_start_matches('\u{1}').to_lowercase();
            tools.iter().filter(|t| t.name.to_lowercase().contains(&q) || t.desc.to_lowercase().contains(&q)).collect()
        }
        _ => tools.iter().collect(),
    }
}

fn store_visible<'a>(apps: &'a [StoreApp], cats: &[String], cat_sel: usize, search: &Option<String>) -> Vec<&'a StoreApp> {
    match search {
        Some(q) if !q.is_empty() => {
            let q = q.trim_start_matches('\u{1}').to_lowercase();
            apps.iter()
                .filter(|a| a.name.to_lowercase().contains(&q) || a.desc.to_lowercase().contains(&q) || a.category.to_lowercase().contains(&q))
                .collect()
        }
        _ => {
            let cat = cats.get(cat_sel).cloned().unwrap_or_default();
            apps.iter().filter(|a| a.category == cat).collect()
        }
    }
}


fn folder_entries() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = env::current_dir() {
        if let Some(parent) = cwd.parent() {
            out.push(parent.to_path_buf());
        }
        if let Ok(read) = fs::read_dir(&cwd) {
            let mut dirs: Vec<PathBuf> = read
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            dirs.sort();
            out.extend(dirs);
        }
    }
    out
}

fn footer_help(cfg: &Config, state: &State) -> String {
    match state.screen {
        Screen::Home => format!(
            "↑↓/jk move · Enter open · letter jumps · Backspace remove · ^B H escape app · ^{} Store · ^{} reorder/keys · ^{} folders · ^Y theme · ^L logo · ^N icons · ^{} update · ^{} search · ^G config · ^E apps · ^D developer · ^{} quit",
            cfg.store_key as char, cfg.edit_key as char, cfg.folders_key as char, cfg.update_key as char, cfg.search_key as char, cfg.quit_key as char
        ),
        Screen::Folders => "↑↓/jk move · Enter open folder · Space use this folder · i type path · ~ home · q/Esc Home".into(),
        Screen::Theme => "↑↓/jk choose · ←→/hl change colour or preset · Enter save · Esc/q cancel".into(),
        Screen::Developer => "q/Esc Home · fork the repo and open a pull request to add your app".into(),
        Screen::Browser => format!(
            "↑↓/jk scroll · {} address/search · 1-9 follow link · b back · {} open in Chrome · Tab/q Home · ^{} quit",
            cfg.browser_key as char, cfg.browser_external_key as char, cfg.quit_key as char
        ),
        Screen::Store => format!(
            "←→/hl category · ↑↓/jk move · Enter install/open · a add to Home · {} update app · d remove from Home · x delete/uninstall · ^{} refresh · ^{} search · Tab/q Home · ^{} quit",
            cfg.app_update_key as char, cfg.update_key as char, cfg.search_key as char, cfg.quit_key as char
        ),
    }
}

fn wrap_help(text: &str, width: usize) -> Vec<String> {
    let width = width.max(20);
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for part in text.split(" · ") {
        let cand = if cur.is_empty() { part.to_string() } else { format!("{} · {}", cur, part) };
        if cand.chars().count() > width && !cur.is_empty() {
            lines.push(cur);
            cur = part.to_string();
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() { lines.push(cur); }
    if lines.is_empty() { lines.push(String::new()); }
    lines
}

fn render(cfg: &Config, tools: &[Tool], apps: &[StoreApp], state: &State, time: &str, date: &str) -> String {
    let (rows, cols) = term_size();
    let b = borders(&cfg.border_style);
    let bc = colour_code(&cfg.border_colour);
    let inner = cols.saturating_sub(2);
    let pad = " ".repeat(cfg.padding);
    let mut lines: Vec<String> = Vec::new();

    let border_line = |l: &str, r: &str| format!("{}{}{}{}{}", bc, l, b.h.repeat(inner), r, RESET);
    let row = |content: String| format!("{}{}{}{}{}{}", bc, b.v, RESET, pad_to(content, inner), bc, b.v.to_string() + RESET);

    lines.push(border_line(b.tl, b.tr));
    // Header: title left, screen + clock right
    let screen_name = match state.screen {
        Screen::Home => "HOME",
        Screen::Store => "STORE",
        Screen::Browser => "BROWSER",
        Screen::Folders => "FOLDERS",
        Screen::Theme => "THEME",
        Screen::Developer => "DEVELOPER",
    };
    let title = format!("{}{}{}{}{}{}", pad, colour_code(&cfg.title_colour), BOLD, UNDERLINE, cfg.title, RESET);
    let mut right = format!("{}{}{}", colour_code(&cfg.accent_colour), screen_name, RESET);
    if cfg.show_clock {
        right.push_str(&format!("  {}{}{}", colour_code(&cfg.accent_colour), time, RESET));
    }
    right.push_str(&pad);
    let gap = inner.saturating_sub(visible_len(&title) + visible_len(&right));
    lines.push(row(format!("{}{}{}", title, " ".repeat(gap), right)));
    // Sub header
    let mut sub = pad.clone();
    let mut bits: Vec<String> = Vec::new();
    if cfg.show_date && !date.is_empty() {
        bits.push(date.to_string());
    }
    if cfg.show_weather {
        let wx = weather(cfg);
        if !wx.is_empty() {
            bits.push(wx);
        }
    }
    if cfg.show_path {
        if let Ok(cwd) = env::current_dir() {
            bits.push(cwd.display().to_string());
        }
    }
    bits.push(format!("v{} · channel {}", VERSION, cfg.channel));
    sub.push_str(&bits.join("  ·  "));
    lines.push(row(format!("{}{}{}", DIM, truncate(&sub, inner), RESET)));
    lines.push(border_line(b.ml, b.mr));

    let help_lines = if cfg.show_footer { wrap_help(&footer_help(cfg, state), inner.saturating_sub(cfg.padding * 2)) } else { Vec::new() };
    let footer_rows = 2 + help_lines.len(); // separator + status row + wrapped shortcuts
    let body_rows = rows.saturating_sub(lines.len() + footer_rows + 1).max(3);
    let list_w = if cfg.show_details && cols >= 76 {
        (inner * cfg.list_width_percent / 100).max(30)
    } else {
        inner
    };
    let detail_w = inner.saturating_sub(list_w + 1);

    // Build left (list) and right (details) columns.
    let mut left: Vec<String> = Vec::new();
    let mut right_col: Vec<String> = Vec::new();

    match state.screen {
        Screen::Home => {
            let visible = filtered_tools(tools, &state.search);
            if visible.is_empty() {
                left.push(format!("{}No apps match.{}", DIM, RESET));
            }
            let home_start = if visible.len() > body_rows {
                state.sel.saturating_sub(body_rows / 2).min(visible.len() - body_rows)
            } else { 0 };
            for (i, t) in visible.iter().enumerate().skip(home_start).take(body_rows) {
                let installed = which(&t.cmd);
                let marker = if i == state.sel { "›" } else { " " };
                let icon = if cfg.show_icons { format!("{}{}{}  ", colour_code(&t.colour), t.icon, RESET) } else { String::new() };
                let desc = if cfg.show_descriptions {
                    if installed {
                        format!(" {}{}{}", DIM, t.desc, RESET)
                    } else {
                        format!(" {}not installed{}", DIM, RESET)
                    }
                } else {
                    String::new()
                };
                let badge = if t.badge { badge_chip() } else if !t.author.is_empty() { unverified_chip(&t.author) } else { String::new() };
                let r = format!("{} [{}]  {}{:<12}{}{}", marker, t.key as char, icon, t.name, desc, badge);
                if i == state.sel {
                    left.push(format!("{}{}{}", bg_code(&cfg.selected_colour), pad_to(r, list_w), RESET));
                } else {
                    left.push(r);
                }
            }
            if let Some(t) = visible.get(state.sel) {
                right_col.push(format!("{}{}{}{}", colour_code(&t.colour), BOLD, t.name, RESET));
                right_col.push(String::new());
                right_col.push(t.desc.clone());
                right_col.push(String::new());
                right_col.push(format!("{}Key{}     {}", DIM, RESET, t.key as char));
                right_col.push(format!("{}Command{} {} {}", DIM, RESET, t.cmd, t.args.join(" ")));
                right_col.push(format!(
                    "{}Status{}  {}",
                    DIM,
                    RESET,
                    if which(&t.cmd) { "installed" } else { "not installed" }
                ));
            }
            if cfg.show_sys {
                right_col.push(String::new());
                right_col.push(format!("{}{}System{}", colour_code(&cfg.accent_colour), BOLD, RESET));
                for l in sys_lines() {
                    right_col.push(l);
                }
            }
            right_col.push(String::new());
            right_col.push(format!("{}Press {} for the Store{}", DIM, cfg.store_key as char, RESET));
            right_col.push(format!("{}Ctrl+E add apps · Ctrl+G config{}", DIM, RESET));
        }
        Screen::Theme => {
            // Left: preset + background/primary/secondary rows. Right: live preview.
            let rows: Vec<(String, String)> = {
                let mut v: Vec<(String, String)> = THEMES.iter().map(|name| {
                    let mark = if cfg.theme == *name { "●" } else { "○" };
                    (format!("{} {}", mark, name), "preset".to_string())
                }).collect();
                v.push(("Background".into(), cfg.background_colour.clone()));
                v.push(("Primary".into(), cfg.primary_colour.clone()));
                v.push(("Secondary".into(), cfg.secondary_colour.clone()));
                v
            };
            left.push(format!("{}{}Choose a preset, or make your own:{}", colour_code(&cfg.accent_colour), BOLD, RESET));
            left.push(String::new());
            for (i, (label, value)) in rows.iter().enumerate() {
                let marker = if i == state.theme_row { "›" } else { " " };
                let swatch = if i >= THEMES.len() {
                    format!("{}  {} ", background_code(value), RESET)
                } else {
                    String::new()
                };
                let r = if i >= THEMES.len() {
                    format!("{} {:<12} {}‹ {} ›", marker, label, swatch, value)
                } else {
                    format!("{} {}", marker, label)
                };
                if i == state.theme_row {
                    left.push(format!("{}{}{}", bg_code(&cfg.selected_colour), pad_to(r, list_w), RESET));
                } else {
                    left.push(r);
                }
            }
            left.push(String::new());
            left.push(format!("{}←→ change · Enter save · Esc cancel{}", DIM, RESET));
            // Live preview mini-hub
            right_col.push(format!("{}{}Preview{}", colour_code(&cfg.accent_colour), BOLD, RESET));
            right_col.push(String::new());
            let pw = 30usize;
            right_col.push(format!("{}{}{}{}", colour_code(&cfg.border_colour), "╭", "─".repeat(pw), "╮"));
            right_col.push(format!("{}{} {}{}{}LEGEND HUB{}  {}HOME{} {}{}", colour_code(&cfg.border_colour), "│", colour_code(&cfg.primary_colour), BOLD, "", RESET, colour_code(&cfg.primary_colour), RESET, colour_code(&cfg.border_colour), "│"));
            right_col.push(format!("{}{} {}{} [r]  Ranger{} {}{}", colour_code(&cfg.border_colour), "│", bg_code(&cfg.secondary_colour), pad_to("› [s]  Shell".to_string(), pw - 2), RESET, colour_code(&cfg.border_colour), "│"));
            right_col.push(format!("{}{}   [a]  Aerc{} {}{}", colour_code(&cfg.border_colour), "│", " ".repeat(pw - 13), colour_code(&cfg.border_colour), "│"));
            right_col.push(format!("{}{} {}{}primary text{}          {}{}", colour_code(&cfg.border_colour), "│", colour_code(&cfg.primary_colour), "", RESET, colour_code(&cfg.border_colour), "│"));
            right_col.push(format!("{}{}{}{}", colour_code(&cfg.border_colour), "╰", "─".repeat(pw), "╯"));
            right_col.push(String::new());
            right_col.push(format!("Background  {}{}  {} {}", background_code(&cfg.background_colour), RESET, cfg.background_colour, ""));
            right_col.push(format!("Primary     {}{}  {} {}", background_code(&cfg.primary_colour), RESET, cfg.primary_colour, ""));
            right_col.push(format!("Secondary   {}{}  {} {}", background_code(&cfg.secondary_colour), RESET, cfg.secondary_colour, ""));
            right_col.push(String::new());
            right_col.push(format!("{}The whole hub behind this{}", DIM, RESET));
            right_col.push(format!("{}menu is the preview.{}", DIM, RESET));
        }
        Screen::Developer => {
            left.push(format!("{}{}Add your app to the Legend Hub Store{}", colour_code(&cfg.title_colour), BOLD, RESET));
            left.push(String::new());
            for line in [
                "1. Fork github.com/mathurMaster47/legend-hub",
                "2. Add one line to catalog.conf:",
                "   Category | key | Name | description | run | install | icon | colour | pause",
                "3. Made your own app? Put the script in apps/",
                "   Community apps end with | community:YourName",
                "   Author name is required — no anonymous apps.",
                "   They get a ⚠ NOT VERIFIED badge + disclaimer.",
                "4. Run: python3 validate_catalog.py",
                "5. Open a pull request. Once merged, every hub",
                "   gets your app on its next Ctrl+U update.",
                "",
                "Rules: terminal apps only, lowercase keys,",
                "real Debian packages or your own script,",
                "installs must never ask questions.",
                "",
                "Full guide: CONTRIBUTING.md in the repo.",
            ] {
                left.push(line.to_string());
            }
        }
        Screen::Store => {
            let cats = categories(apps);
            // Category tabs row: scrolls so the selected category is always
            // fully visible, with < > markers when more are off-screen.
            let widths: Vec<usize> = cats.iter().map(|c| c.chars().count() + 3).collect();
            let mut start = 0usize;
            while start < state.cat_sel {
                let used: usize = widths[start..=state.cat_sel].iter().sum();
                if used <= list_w.saturating_sub(4) { break; }
                start += 1;
            }
            let mut tabs = String::new();
            let mut used = 0usize;
            if start > 0 { tabs.push_str(&format!("{}< {}", DIM, RESET)); used += 2; }
            let mut end = start;
            for i in start..cats.len() {
                if used + widths[i] > list_w.saturating_sub(2) && i > start { break; }
                used += widths[i];
                end = i + 1;
                if i == state.cat_sel && state.search.as_deref().unwrap_or("").is_empty() {
                    tabs.push_str(&format!("{} {} {} ", bg_code(&cfg.selected_colour), cats[i], RESET));
                } else {
                    tabs.push_str(&format!("{}{}{}  ", DIM, cats[i], RESET));
                }
            }
            if end < cats.len() { tabs.push_str(&format!("{}>{}", DIM, RESET)); }
            left.push(tabs);
            left.push(String::new());
            let visible = store_visible(apps, &cats, state.cat_sel, &state.search);
            if visible.is_empty() {
                left.push(format!("{}Nothing here. Press {} to refresh the catalog.{}", DIM, cfg.update_key as char, RESET));
            }
            let store_rows = body_rows.saturating_sub(2).max(3);
            let store_start = if visible.len() > store_rows {
                state.store_sel.saturating_sub(store_rows / 2).min(visible.len() - store_rows)
            } else { 0 };
            for (i, a) in visible.iter().enumerate().skip(store_start).take(store_rows) {
                let marker = if i == state.store_sel { "›" } else { " " };
                let icon = if cfg.show_icons { format!("{}{}{}  ", colour_code(&a.colour), a.icon, RESET) } else { String::new() };
                let badge = if a.installed() {
                    format!(" {}✓ installed{}", colour_code("green"), RESET)
                } else {
                    String::new()
                };
                let desc = if cfg.show_descriptions { format!(" {}{}{}", DIM, a.desc, RESET) } else { String::new() };
                let made = if a.badge { badge_chip() } else if !a.author.is_empty() { unverified_chip(&a.author) } else { String::new() };
                let r = format!("{} [{}]  {}{:<14}{}{}{}", marker, a.key as char, icon, a.name, desc, badge, made);
                if i == state.store_sel {
                    left.push(format!("{}{}{}", bg_code(&cfg.selected_colour), pad_to(r, list_w), RESET));
                } else {
                    left.push(r);
                }
            }
            if let Some(a) = visible.get(state.store_sel) {
                right_col.push(format!("{}{}{}{}", colour_code(&a.colour), BOLD, a.name, RESET));
                right_col.push(format!("{}{}{}", DIM, a.category, RESET));
                if a.badge {
                    right_col.push(badge_chip());
                } else if !a.author.is_empty() {
                    right_col.push(unverified_chip(&a.author));
                    right_col.push(format!("{}Community app by {}.{}", colour_code("orange"), a.author, RESET));
                    right_col.push(format!("{}Not verified by Legend Hub.{}", colour_code("orange"), RESET));
                    right_col.push(format!("{}Install and open at your own risk.{}", colour_code("orange"), RESET));
                }
                right_col.push(String::new());
                right_col.push(a.desc.clone());
                right_col.push(String::new());
                right_col.push(format!("{}Run{}     {}", DIM, RESET, a.run));
                right_col.push(format!("{}Key{}     {}", DIM, RESET, a.key as char));
                right_col.push(format!("{}Status{}  {}", DIM, RESET, if a.installed() { "installed ✓" } else { "not installed" }));
                right_col.push(String::new());
                right_col.push(format!("{}Installs quietly behind{}", DIM, RESET));
                right_col.push(format!("{}a progress bar + mini-game.{}", DIM, RESET));
                right_col.push(format!("{}No CLI is shown.{}", DIM, RESET));
                right_col.push(String::new());
                if a.installed() {
                    right_col.push(format!("{}Enter opens it · {} updates it{}", DIM, cfg.app_update_key as char, RESET));
                    right_col.push(format!("{}to the latest version.{}", DIM, RESET));
                } else {
                    right_col.push(format!("{}Enter installs it and adds it to Home.{}", DIM, RESET));
                }
            }
            right_col.push(String::new());
            right_col.push(format!("{}Catalog: {}{}", DIM, cfg.repo_url, RESET));
        }
        Screen::Browser => {
            left.push(format!("{}{}{}{}", colour_code(&cfg.accent_colour), BOLD, truncate(&state.browser_url, list_w), RESET));
            left.push(String::new());
            if state.browser_lines.is_empty() {
                left.push(format!("{}Press {} and type a web address or search.{}", DIM, cfg.browser_key as char, RESET));
                left.push(format!("{}Example: example.com  or  raspberry pi 5{}", DIM, RESET));
            }
            for l in &state.browser_lines {
                left.push(l.clone());
            }
            right_col.push(format!("{}{}Links{}", colour_code(&cfg.accent_colour), BOLD, RESET));
            right_col.push(format!("{}Press 1-9 to follow{}", DIM, RESET));
            right_col.push(String::new());
            for (i, (text, _url)) in state.browser_links.iter().take(9).enumerate() {
                right_col.push(format!("[{}] {}", i + 1, truncate(text, detail_w.saturating_sub(6))));
            }
            if state.browser_links.len() > 9 {
                right_col.push(format!("{}…and {} more{}", DIM, state.browser_links.len() - 9, RESET));
            }
            right_col.push(String::new());
            right_col.push(format!("{}Text browser: no JS,{}", DIM, RESET));
            right_col.push(format!("{}no images. {} opens{}", DIM, cfg.browser_external_key as char, RESET));
            right_col.push(format!("{}the page in Chrome.{}", DIM, RESET));
        }
        Screen::Folders => {
            let cwd = env::current_dir().map(|p| p.display().to_string()).unwrap_or_default();
            left.push(format!("{}{}{}{}", colour_code(&cfg.accent_colour), BOLD, truncate(&cwd, list_w), RESET));
            left.push(String::new());
            let entries = folder_entries();
            if entries.is_empty() {
                left.push(format!("{}No folders here.{}", DIM, RESET));
            }
            for (i, path) in entries.iter().enumerate() {
                let marker = if i == state.folder_sel { "›" } else { " " };
                let name = if i == 0 && path.parent().is_some() && env::current_dir().map(|c| c.parent() == Some(path.as_path())).unwrap_or(false) {
                    ".. (up)".to_string()
                } else {
                    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.display().to_string())
                };
                let icon = if cfg.show_icons { format!("{}{}{}  ", colour_code("yellow"), '\u{f07b}', RESET) } else { String::new() };
                let r = format!("{} {}{}", marker, icon, name);
                if i == state.folder_sel {
                    left.push(format!("{}{}{}", bg_code(&cfg.selected_colour), pad_to(r, list_w), RESET));
                } else {
                    left.push(r);
                }
            }
            right_col.push(format!("{}{}Go to a folder{}", colour_code(&cfg.accent_colour), BOLD, RESET));
            right_col.push(String::new());
            right_col.push("Enter opens the folder.".into());
            right_col.push("Space stays here and".into());
            right_col.push("goes back Home.".into());
            right_col.push(String::new());
            right_col.push(format!("{}Apps then run from here —{}", DIM, RESET));
            right_col.push(format!("{}Shell, Ranger and Git{}", DIM, RESET));
            right_col.push(format!("{}all start in this folder,{}", DIM, RESET));
            right_col.push(format!("{}so Git works in any repo.{}", DIM, RESET));
            right_col.push(String::new());
            right_col.push(format!("{}i type a path · ~ home{}", DIM, RESET));
        }
    }

    // Scroll the list so the selection stays visible.
    let sel_row = match state.screen {
        Screen::Home => state.sel,
        Screen::Store => state.store_sel + 2,
        Screen::Browser => state.browser_scroll + 2,
        Screen::Folders => state.folder_sel + 2,
        Screen::Theme => state.theme_row + 2,
        Screen::Developer => 0,
    };
    let start = if sel_row >= body_rows { sel_row + 1 - body_rows } else { 0 };
    for i in 0..body_rows {
        let l = left.get(start + i).cloned().unwrap_or_default();
        if detail_w > 10 {
            let r = right_col.get(i).cloned().unwrap_or_default();
            lines.push(row(format!(
                "{}{}{}│{} {}",
                pad,
                pad_to(l, list_w.saturating_sub(cfg.padding)),
                bc,
                RESET,
                pad_to(r, detail_w.saturating_sub(1))
            )));
        } else {
            lines.push(row(format!("{}{}", pad, l)));
        }
    }

    lines.push(border_line(b.ml, b.mr));
    if let Some(prompt) = &state.confirm {
        lines.push(row(format!("{}{}  {}  [y/n]{}", pad, colour_code("yellow"), truncate(prompt, inner.saturating_sub(10)), RESET)));
    } else if let Some(q) = &state.folder_input {
        lines.push(row(format!("{}{}Folder path: {}▌{}", pad, colour_code(&cfg.accent_colour), q, RESET)));
    } else if let Some(q) = &state.browser_input {
        lines.push(row(format!("{}{}Address/search: {}▌{}", pad, colour_code(&cfg.accent_colour), q, RESET)));
    } else if let Some(q) = state.search.as_ref().filter(|q| !q.starts_with('\u{1}')) {
        lines.push(row(format!("{}{}Search: {}▌{}", pad, colour_code(&cfg.accent_colour), q, RESET)));
    } else if state.assign_key {
        lines.push(row(format!("{}{}Press the new key for this app… (Esc cancels){}", pad, colour_code("yellow"), RESET)));
    } else if state.edit_mode {
        lines.push(row(format!("{}{}EDIT: ↑↓ select · [ ] move app · c change key · e/Esc done (saved automatically){}", pad, colour_code("yellow"), RESET)));
    } else if !state.status.is_empty() {
        lines.push(row(format!("{}{}{}{}", pad, colour_code("green"), truncate(&state.status, inner.saturating_sub(cfg.padding * 2)), RESET)));
    } else {
        lines.push(row(String::new()));
    }
    if cfg.show_footer {
        for hl in &help_lines {
            lines.push(row(format!("{}{}{}{}", pad, DIM, hl, RESET)));
        }
    }
    lines.push(border_line(b.bl, b.br));

    // Fullscreen: exactly `rows` lines, cursor home, no scroll.
    lines.truncate(rows);
    while lines.len() < rows {
        lines.push(String::new());
    }
    with_background(cfg, format!("\x1b[H{}", lines.join("\r\n")))
}



fn logo_path() -> PathBuf { config_dir().join("logo.txt") }

const DEFAULT_LOGO: &str = "\
        ♛
   L E G E N D
      H U B
";

fn load_logo() -> Vec<String> {
    if let Ok(text) = fs::read_to_string(logo_path()) {
        let lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
        if lines.iter().any(|l| !l.trim().is_empty()) {
            return lines;
        }
    }
    DEFAULT_LOGO.lines().map(|l| l.to_string()).collect()
}

/// Last "NN%" in a chunk of log text, if any.
fn last_percent(text: &str) -> Option<usize> {
    let mut found = None;
    for token in text.split(|c: char| !(c.is_ascii_digit() || c == '%')) {
        if let Some(num) = token.strip_suffix('%') {
            if let Ok(v) = num.parse::<usize>() {
                if v <= 100 {
                    found = Some(v);
                }
            }
        }
    }
    found
}

/// Realistic git progress: git reports each phase 0-100% separately
/// (Receiving objects, then Resolving deltas), so map the phases onto
/// one overall bar instead of letting it jump back to 0 between them.
fn git_progress(text: &str) -> Option<usize> {
    if let Some(i) = text.rfind("Resolving deltas:") {
        if let Some(v) = last_percent(&text[i..]) {
            return Some(70 + v * 29 / 100);
        }
    }
    if let Some(i) = text.rfind("Receiving objects:") {
        if let Some(v) = last_percent(&text[i..]) {
            return Some(10 + v * 60 / 100);
        }
    }
    if text.contains("Counting objects:") || text.contains("Compressing objects:") {
        return Some(5);
    }
    last_percent(text)
}

/// A progress bar must never go backwards, whatever the log says.
fn monotonic(shown: usize, target: usize) -> usize {
    shown.max(target.min(99))
}

/// Fullscreen logo + progress bar while a background job runs. No CLI shown.
fn run_with_progress(
    cfg: &Config,
    stdout: &mut io::Stdout,
    stdin: &mut io::Stdin,
    title: &str,
    stage: &str,
    mut child: std::process::Child,
    log_path: &PathBuf,
) -> std::process::ExitStatus {
    stty(&["raw", "-echo", "min", "0", "time", "1"]);
    let logo = load_logo();
    let started = std::time::Instant::now();
    let mut shown_pct = 0usize;
    let status = loop {
        let mut buf = [0u8; 8];
        let _ = stdin.read(&mut buf); // swallow keys, 0.1s tick
        let (rows, cols) = term_size();
        let b = borders(&cfg.border_style);
        let bc = colour_code(&cfg.border_colour);
        let inner = cols.saturating_sub(2);
        let bar_w = 44usize.min(cols.saturating_sub(16));
        // Realistic progress: use the actual % git reports in the log when
        // there is one; otherwise estimate from elapsed time with a curve
        // that approaches 95% and only reaches 100% when the job finishes.
        // The bar never goes backwards.
        let log_text = fs::read_to_string(log_path).unwrap_or_default();
        let reported = git_progress(&log_text);
        let elapsed = started.elapsed().as_secs_f64();
        let estimated = (95.0 * (1.0 - (-elapsed / 6.0).exp())) as usize;
        // Whichever is further along, and never backwards: the estimate
        // keeps the bar creeping while git/rustc are quiet, the reported
        // figure takes over when it is ahead.
        shown_pct = monotonic(shown_pct, reported.unwrap_or(0).max(estimated));
        let pct = shown_pct;
        let filled = bar_w * pct / 100;
        let bar = format!(
            "{}{}{}{}{}",
            colour_code("green"), "█".repeat(filled), DIM, "░".repeat(bar_w - filled), RESET
        );
        let mut art: Vec<String> = Vec::new();
        for line in &logo {
            art.push(format!("{}{}{}{}", colour_code(&cfg.splash_colour), BOLD, line, RESET));
        }
        art.push(String::new());
        art.push(format!("{}{}{}{}", colour_code(&cfg.title_colour), BOLD, title, RESET));
        art.push(String::new());
        art.push(bar);
        art.push(format!("{}{} · {}% · {}s{}", DIM, stage, pct, started.elapsed().as_secs(), RESET));
        let mut lines: Vec<String> = Vec::new();
        lines.push(format!("{}{}{}{}{}", bc, b.tl, b.h.repeat(inner), b.tr, RESET));
        let body = rows.saturating_sub(2);
        let top = body.saturating_sub(art.len()) / 2;
        for i in 0..body {
            let content = if i >= top && i < top + art.len() {
                let a = &art[i - top];
                let left = inner.saturating_sub(visible_len(a)) / 2;
                format!("{}{}", " ".repeat(left), a)
            } else {
                String::new()
            };
            lines.push(format!("{}{}{}{}{}{}", bc, b.v, RESET, pad_to(content, inner), bc, b.v.to_string() + RESET));
        }
        lines.push(format!("{}{}{}{}{}", bc, b.bl, b.h.repeat(inner), b.br, RESET));
        lines.truncate(rows);
        let _ = write!(stdout, "{}", with_background(cfg, format!("\x1b[H{}", lines.join("\r\n"))));
        let _ = stdout.flush();
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {}
            Err(_) => break child.wait().unwrap_or_else(|_| std::process::exit(1)),
        }
    };
    stty(&["raw", "-echo", "-ixon", "min", "0", "time", "10"]);
    status
}

fn render_splash(cfg: &Config) -> String {
    let (rows, cols) = term_size();
    let b = borders(&cfg.border_style);
    let bc = colour_code(&cfg.border_colour);
    let inner = cols.saturating_sub(2);
    let sc = colour_code(&cfg.splash_colour);
    // Crown, title spaced out, tagline, version — all centred.
    let mut art: Vec<String> = load_logo()
        .iter()
        .map(|line| format!("{}{}{}{}", sc, BOLD, line, RESET))
        .collect();
    art.push(String::new());
    art.push(format!("{}{}{}", DIM, cfg.splash_text, RESET));
    art.push(String::new());
    art.push(format!("{}v{} · channel {}{}", DIM, VERSION, cfg.channel, RESET));
    art.push(String::new());
    art.push(format!("{}press any key{}", DIM, RESET));
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("{}{}{}{}{}", bc, b.tl, b.h.repeat(inner), b.tr, RESET));
    let body = rows.saturating_sub(2);
    let top = body.saturating_sub(art.len()) / 2;
    for i in 0..body {
        let content = if i >= top && i < top + art.len() {
            let a = &art[i - top];
            let w = visible_len(a);
            let left = inner.saturating_sub(w) / 2;
            format!("{}{}", " ".repeat(left), a)
        } else {
            String::new()
        };
        lines.push(format!("{}{}{}{}{}{}", bc, b.v, RESET, pad_to(content, inner), bc, b.v.to_string() + RESET));
    }
    lines.push(format!("{}{}{}{}{}", bc, b.bl, b.h.repeat(inner), b.br, RESET));
    lines.truncate(rows);
    with_background(cfg, format!("\x1b[H{}", lines.join("\r\n")))
}

fn show_splash(cfg: &Config, stdout: &mut io::Stdout, stdin: &mut io::Stdin) {
    if !cfg.show_splash {
        return;
    }
    let _ = write!(stdout, "{}", render_splash(cfg));
    let _ = stdout.flush();
    // Raw reads time out every second; any key skips the splash.
    let mut waited = 0usize;
    let mut buf = [0u8; 16];
    loop {
        match stdin.read(&mut buf) {
            Ok(0) => {
                waited += 1;
                if cfg.splash_seconds > 0 && waited >= cfg.splash_seconds {
                    break;
                }
            }
            Ok(_) => break,
            Err(_) => break,
        }
    }
}


// ---------- Built-in text browser ----------

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", byte)),
        }
    }
    out
}

fn resolve_url(base: &str, href: &str) -> String {
    let href = href.trim();
    if href.starts_with("http://") || href.starts_with("https://") || href.starts_with("file://") {
        return href.to_string();
    }
    if let Some(rest) = href.strip_prefix("//") {
        let scheme = base.split("://").next().unwrap_or("https");
        return format!("{}://{}", scheme, rest);
    }
    // DuckDuckGo result links wrap the real URL in uddg=
    if let Some(pos) = href.find("uddg=") {
        let enc = &href[pos + 5..];
        let enc = enc.split('&').next().unwrap_or(enc);
        let mut decoded = String::new();
        let bytes = enc.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                if let Ok(v) = u8::from_str_radix(&enc[i + 1..i + 3], 16) {
                    decoded.push(v as char);
                    i += 3;
                    continue;
                }
            }
            decoded.push(bytes[i] as char);
            i += 1;
        }
        if decoded.starts_with("http") {
            return decoded;
        }
    }
    if let Some((scheme_host, _)) = base.split_once("://") {
        let host = scheme_host;
        let _ = host;
    }
    if href.starts_with('/') {
        if let Some(idx) = base.find("://") {
            let rest = &base[idx + 3..];
            let host = rest.split('/').next().unwrap_or(rest);
            return format!("{}://{}{}", &base[..idx], host, href);
        }
    }
    // Relative to the current directory.
    let dir = base.rsplit_once('/').map(|(d, _)| d).unwrap_or(base);
    format!("{}/{}", dir, href)
}

fn decode_entities(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
        .replace("&hellip;", "…")
}

fn parse_html(html: &str, base: &str) -> (Vec<String>, Vec<(String, String)>) {
    // Drop script/style/head blocks.
    let mut cleaned = String::new();
    let lower = html.to_lowercase();
    let mut i = 0;
    while i < html.len() {
        let mut skipped = false;
        for tag in ["<script", "<style", "<head", "<noscript", "<svg"] {
            if lower[i..].starts_with(tag) {
                let close = format!("</{}>", &tag[1..]);
                if let Some(end) = lower[i..].find(&close) {
                    i += end + close.len();
                    skipped = true;
                    break;
                }
            }
        }
        if skipped {
            continue;
        }
        let ch_len = html[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        cleaned.push_str(&html[i..i + ch_len]);
        i += ch_len;
    }

    // Extract links and mark them [n] in the text.
    let mut links: Vec<(String, String)> = Vec::new();
    let mut marked = String::new();
    let cl = cleaned.to_lowercase();
    let mut j = 0;
    while j < cleaned.len() {
        if cl[j..].starts_with("<a ") || cl[j..].starts_with("<a>") {
            if let Some(tag_end) = cleaned[j..].find('>') {
                let tag = &cleaned[j..j + tag_end];
                let href = tag
                    .split("href=")
                    .nth(1)
                    .map(|rest| {
                        let rest = rest.trim_start();
                        if let Some(stripped) = rest.strip_prefix('"') {
                            stripped.split('"').next().unwrap_or("").to_string()
                        } else if let Some(stripped) = rest.strip_prefix('\'') {
                            stripped.split('\'').next().unwrap_or("").to_string()
                        } else {
                            rest.split_whitespace().next().unwrap_or("").to_string()
                        }
                    })
                    .unwrap_or_default();
                if let Some(close) = cl[j..].find("</a>") {
                    let inner = &cleaned[j + tag_end + 1..j + close];
                    let text = strip_tags(inner);
                    let text = decode_entities(text.trim());
                    if !href.is_empty() && !href.starts_with('#') && !href.starts_with("javascript:") && links.len() < 60 {
                        links.push((if text.is_empty() { href.clone() } else { text.clone() }, resolve_url(base, &href)));
                        marked.push_str(&format!("{} [{}] ", text, links.len()));
                    } else {
                        marked.push_str(&text);
                    }
                    j += close + 4;
                    continue;
                }
            }
        }
        let ch_len = cleaned[j..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        marked.push_str(&cleaned[j..j + ch_len]);
        j += ch_len;
    }

    // Block tags become line breaks, then strip the rest.
    let mut text = marked;
    for tag in ["</p>", "</div>", "</li>", "</tr>", "</h1>", "</h2>", "</h3>", "</h4>", "<br>", "<br/>", "<br />"] {
        text = text.replace(tag, "\n");
        text = text.replace(&tag.to_uppercase(), "\n");
    }
    let text = decode_entities(&strip_tags(&text));
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            if lines.last().map(|l: &String| !l.is_empty()).unwrap_or(false) {
                lines.push(String::new());
            }
        } else {
            // Wrap at ~100 chars; render truncates to the pane anyway.
            let mut rest = line.as_str();
            while rest.chars().count() > 100 {
                let cut = rest.char_indices().nth(100).map(|(i, _)| i).unwrap_or(rest.len());
                let split = rest[..cut].rfind(' ').unwrap_or(cut);
                lines.push(rest[..split].to_string());
                rest = rest[split..].trim_start();
            }
            lines.push(rest.to_string());
        }
        if lines.len() > 2000 {
            break;
        }
    }
    while lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    (lines, links)
}

fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn fetch_page(cfg: &Config, stdout: &mut io::Stdout, input: &str) -> (String, Vec<String>, Vec<(String, String)>, String) {
    let input = input.trim();
    let url = if input.starts_with("http://") || input.starts_with("https://") || input.starts_with("file://") {
        input.to_string()
    } else if input.contains('.') && !input.contains(' ') {
        format!("https://{}", input)
    } else {
        format!("{}{}", cfg.search_engine, url_encode(input))
    };
    let _ = stdout;
    let output = Command::new("curl")
        .args(["-L", "-s", "--max-time", "20", "-A", "Mozilla/5.0 (Legend Hub text browser)", &url])
        .output();
    match output {
        Ok(out) if !out.stdout.is_empty() => {
            let html = String::from_utf8_lossy(&out.stdout);
            let (lines, links) = parse_html(&html, &url);
            if lines.is_empty() {
                (url, vec!["(page had no readable text — try O to open it in Chrome)".into()], links, String::new())
            } else {
                (url, lines, links, String::new())
            }
        }
        Ok(_) => (url, Vec::new(), Vec::new(), "Nothing came back — check the address / connection".into()),
        Err(e) => (url, Vec::new(), Vec::new(), format!("curl failed: {}", e)),
    }
}

// ---------- Actions ----------

fn enter_screen(stdout: &mut io::Stdout) {
    stty(&["raw", "-echo", "-ixon", "min", "0", "time", "10"]);
    let _ = write!(stdout, "\x1b[?1049h\x1b[?25l\x1b[2J");
    let _ = stdout.flush();
}

fn leave_screen(stdout: &mut io::Stdout) {
    let _ = write!(stdout, "\x1b[?25h\x1b[?1049l");
    let _ = stdout.flush();
    stty(&["sane"]);
}

fn run_cooked(stdout: &mut io::Stdout, cmd: &str, args: &[String], pause: bool) -> String {
    // Stay on the hub's alternate screen and clear it: apps open on a clean
    // fullscreen page, never dumped into the shell scrollback ("the CLI place").
    let _ = write!(stdout, "\x1b[?25h\x1b[2J\x1b[H");
    let _ = stdout.flush();
    stty(&["sane"]);
    let expanded = expand_home(cmd);
    let expanded_args: Vec<String> = args.iter().map(|a| expand_home(a).display().to_string()).collect();
    ESCAPE_REQUESTED.store(false, std::sync::atomic::Ordering::SeqCst);
    let mut command = Command::new(&expanded);
    command.args(&expanded_args);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            command.pre_exec(|| {
                extern "C" { fn setsid() -> i32; }
                setsid();
                Ok(())
            });
        }
    }
    let msg = match command.spawn() {
        Ok(mut child) => {
            let pid = child.id();
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break String::new(),
                    Ok(None) => {
                        if ESCAPE_REQUESTED.load(std::sync::atomic::Ordering::SeqCst) {
                            // Escape hatch: kill the app's whole process group
                            // and come straight back to the hub.
                            #[cfg(unix)]
                            {
                                let _ = Command::new("kill").args(["-TERM", &format!("-{}", pid)]).status();
                            }
                            #[cfg(windows)]
                            {
                                let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).status();
                            }
                            let _ = child.wait();
                            break "Escaped back to Legend Hub ✓".to_string();
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                    Err(e) => break format!("could not wait for {}: {}", cmd, e),
                }
            }
        }
        Err(e) => format!("could not start {}: {}", cmd, e),
    };
    if pause {
        print!("\nPress Enter to go back to Legend Hub…");
        let _ = io::stdout().flush();
        let mut buf = String::new();
        let _ = io::stdin().read_line(&mut buf);
    }
    enter_screen(stdout);
    msg
}

fn editor(cfg: &Config) -> String {
    if !cfg.editor.is_empty() {
        cfg.editor.clone()
    } else {
        env::var("EDITOR").unwrap_or_else(|_| "nano".into())
    }
}

fn edit_file(cfg: &Config, stdout: &mut io::Stdout, path: &PathBuf, seed: &str) -> String {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if !path.exists() {
        let _ = fs::write(path, seed);
    }
    run_cooked(stdout, &editor(cfg), &[path.display().to_string()], false)
}

/// Clone or pull the store/update repo. Returns a status message.
fn refresh_repo(cfg: &Config, stdout: &mut io::Stdout, stdin: &mut io::Stdin) -> String {
    // Git runs behind the logo + progress bar — no CLI is shown.
    if !which("git") {
        return "git is not installed, using the built-in catalog".into();
    }
    let dir = repo_dir();
    let _ = fs::create_dir_all(cache_dir());
    let log_path = cache_dir().join("update.log");
    let log = match fs::File::create(&log_path) {
        Ok(f) => f,
        Err(e) => return format!("could not create update log: {}", e),
    };
    let log_err = match log.try_clone() {
        Ok(f) => f,
        Err(e) => return format!("could not create update log: {}", e),
    };
    let child = if dir.join(".git").exists() {
        Command::new("git")
            .args(["-C", &dir.display().to_string(), "pull", "--progress", "--ff-only", "origin", &cfg.channel])
            .stdout(log).stderr(log_err).spawn()
    } else {
        Command::new("git")
            .args(["clone", "--progress", "--depth", "1", "--branch", &cfg.channel, &cfg.repo_url, &dir.display().to_string()])
            .stdout(log).stderr(log_err).spawn()
    };
    match child {
        Ok(c) => {
            let status = run_with_progress(cfg, stdout, stdin, "Updating Legend Hub", "Fetching catalog from GitHub", c, &log_path);
            if status.success() {
                "Catalog updated from GitHub ✓".into()
            } else {
                "Could not update (offline?), using cached catalog".into()
            }
        }
        Err(e) => format!("git failed: {}", e),
    }
}

fn repo_version() -> Option<String> {
    fs::read_to_string(repo_dir().join("VERSION")).ok().map(|s| s.trim().to_string())
}

/// Build the repo's hub.rs over the installed binary, then restart.
fn self_update(cfg: &Config, stdout: &mut io::Stdout, stdin: &mut io::Stdin) -> String {
    let src = repo_dir().join("hub.rs");
    if !src.exists() {
        return "No hub.rs in the repo yet — nothing to update to".into();
    }
    if !which("rustc") {
        return "rustc not found — source ~/.cargo/env, or reinstall Rust".into();
    }
    let target = expand_home(&cfg.binary_path);
    let tmp = target.with_extension("new");
    let _ = fs::create_dir_all(cache_dir());
    let log_path = cache_dir().join("update.log");
    let log = match fs::File::create(&log_path) {
        Ok(f) => f,
        Err(e) => return format!("could not create update log: {}", e),
    };
    let log_err = match log.try_clone() {
        Ok(f) => f,
        Err(e) => return format!("could not create update log: {}", e),
    };
    let child = Command::new("rustc")
        .args(["-O", "-C", "strip=symbols", &src.display().to_string(), "-o", &tmp.display().to_string()])
        .stdout(log).stderr(log_err).spawn();
    match child {
        Ok(c) => {
            let status = run_with_progress(cfg, stdout, stdin, "Updating Legend Hub", "Building the new version", c, &log_path);
            if status.success() {
                if fs::rename(&tmp, &target).is_ok() {
                    let _ = Command::new(&target).status();
                    std::process::exit(0);
                }
                "Built the update but could not replace the binary".into()
            } else {
                "Update build failed, still on the old version (log in ~/.local/share/legend-hub/update.log)".into()
            }
        }
        Err(e) => format!("could not run rustc: {}", e),
    }
}

fn install_progress(log: &PathBuf) -> (Option<usize>, &'static str) {
    let text = fs::read_to_string(log).unwrap_or_default();
    let pct = last_percent(&text);
    let stage = if text.contains("Setting up") {
        "Setting up…"
    } else if text.contains("Unpacking") {
        "Unpacking…"
    } else if text.contains("Get:") || text.contains("Downloading") {
        "Downloading…"
    } else if text.contains("Reading package lists") {
        "Reading package lists…"
    } else {
        "Working…"
    };
    let stage_pct = match stage {
        "Setting up…" => Some(90),
        "Unpacking…" => Some(70),
        "Downloading…" => Some(40),
        "Reading package lists…" => Some(15),
        _ => None,
    };
    (pct.or(stage_pct), stage)
}

fn prompt_password(cfg: &Config, stdout: &mut io::Stdout, stdin: &mut io::Stdin, app_name: &str) -> Option<String> {
    // Masked password entry inside the hub — no CLI is ever shown.
    let mut password = String::new();
    let mut buf = [0u8; 32];
    loop {
        let (rows, cols) = term_size();
        let b = borders(&cfg.border_style);
        let bc = colour_code(&cfg.border_colour);
        let inner = cols.saturating_sub(2);
        let mut lines: Vec<String> = Vec::new();
        lines.push(format!("{}{}{}{}{}", bc, b.tl, b.h.repeat(inner), b.tr, RESET));
        let body = rows.saturating_sub(2);
        for i in 0..body {
            let content = match i {
                x if x == body / 2 - 2 => format!("  {} needs your password", app_name),
                x if x == body / 2 => format!("  Password: {}", "*".repeat(password.len())),
                x if x == body / 2 + 2 => format!("  {}Enter confirms · Esc cancels · it is only given to sudo{}", DIM, RESET),
                _ => String::new(),
            };
            lines.push(format!("{}{}{}{}{}{}", bc, b.v, RESET, pad_to(content, inner), bc, b.v.to_string() + RESET));
        }
        lines.push(format!("{}{}{}{}{}", bc, b.bl, b.h.repeat(inner), b.br, RESET));
        lines.truncate(rows);
        let _ = write!(stdout, "{}", with_background(cfg, format!("\x1b[H{}", lines.join("\r\n"))));
        let _ = stdout.flush();
        match stdin.read(&mut buf) {
            Ok(0) => continue,
            Ok(n) => {
                for &byte in &buf[..n] {
                    match byte {
                        b'\r' | b'\n' => return Some(password),
                        0x1b | 0x03 => return None,
                        0x7f | 0x08 => {
                            password.pop();
                        }
                        0x20..=0x7e => password.push(byte as char),
                        _ => {}
                    }
                }
            }
            Err(_) => return None,
        }
    }
}

/// Install with NO CLI shown: progress bar + a mini catch-the-stars game.
/// Output goes to a log file; the Shell app is there if they want to DIY.
fn install_app(cfg: &Config, stdout: &mut io::Stdout, stdin: &mut io::Stdin, app: &StoreApp) -> String {
    job_app(cfg, stdout, stdin, app, &app.install.clone(), "Installing")
}

/// Update an installed app in place: re-running its install command pulls
/// the latest version (our made-for-Legend-Hub scripts, or the newest
/// package), so there is no uninstall-then-reinstall dance.
fn update_app(cfg: &Config, stdout: &mut io::Stdout, stdin: &mut io::Stdin, app: &StoreApp) -> String {
    job_app(cfg, stdout, stdin, app, &app.install.clone(), "Updating")
}

fn uninstall_command(app: &StoreApp) -> Option<String> {
    if app.badge || !app.author.is_empty() {
        // Made-for-Legend-Hub and community apps are a script in ~/.local/bin — removing
        // that script is the uninstall. Shared helpers it installed (like
        // chafa for Legend Images) are left alone for other apps.
        let script = app.run_cmd();
        if script.starts_with("~/") && !script.contains('\'') {
            return Some(format!("rm -f '{}'", expand_home(script).display()));
        }
    }
    if app.name == "Browsh" {
        return Some("sudo apt remove -y browsh".into());
    }
    // Derive from "sudo apt install -y pkg1 pkg2": remove the same packages.
    let mut packages: Vec<&str> = Vec::new();
    let mut words = app.install.split_whitespace().peekable();
    while let Some(w) = words.next() {
        if w == "install" {
            for pkg in words.by_ref() {
                if pkg == "&&" || pkg == ";" { break; }
                if pkg.starts_with('-') || pkg.ends_with(".deb") || pkg.contains('/') { continue; }
                packages.push(pkg);
            }
            break;
        }
    }
    if packages.is_empty() {
        None
    } else {
        Some(format!("sudo apt remove -y {}", packages.join(" ")))
    }
}


/// Pick a Home key for a Store app that never clashes with the hub's own
/// shortcuts (quit/store/update/search/edit/folders/browser, j/k movement)
/// or with an app already on Home. Catalog keys are only a suggestion.
fn free_key(cfg: &Config, app: &StoreApp) -> u8 {
    // Control bar is Ctrl+letter, so plain letters belong to apps.
    // Only j/k movement is reserved.
    let reserved = [b'j', b'k', b'q']; // q is Exit
    let taken: Vec<u8> = load_tools(cfg)
        .iter()
        .filter(|tool| tool.name != app.name)
        .map(|tool| tool.key)
        .collect();
    if !reserved.contains(&app.key) && !taken.contains(&app.key) {
        return app.key;
    }
    for candidate in b"bdhilpvwxz0123456789;,.-=[]\\'`!@#$%^&*()_+{}|:<>?".iter() {
        if !reserved.contains(candidate) && !taken.contains(candidate) {
            return *candidate;
        }
    }
    app.key
}


/// Add a Store app to Home (apps.conf) if it is not there yet, picking a
/// clash-free key. Returns true if it was added. Pre-installed apps like
/// python3 use this too: being installed is not the same as being on Home.
fn add_to_home(cfg: &Config, app: &StoreApp) -> bool {
    let path = apps_conf_path();
    let existing = fs::read_to_string(&path).unwrap_or_default();
    if existing.lines().any(|l| {
        let parts: Vec<&str> = l.split('|').map(|s| s.trim()).collect();
        parts.len() >= 2 && parts[1] == app.name
    }) {
        return false;
    }
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let home_key = free_key(cfg, app);
    let line = format!(
        "{} | {} | {} | {} | {:x} | {} | {}{}",
        home_key as char, app.name, app.desc, app.run, app.icon as u32,
        app.colour, app.pause,
        if app.badge { " | legend".to_string() } else if !app.author.is_empty() { format!(" | community:{}", app.author) } else { String::new() }
    );
    let _ = fs::write(&path, format!("{}{}\n", existing, line));
    true
}

fn job_app(cfg: &Config, stdout: &mut io::Stdout, stdin: &mut io::Stdin, app: &StoreApp, job_command: &str, verb: &str) -> String {
    // Translate the Debian catalog command to this machine's package manager.
    let translated = translate_command(job_command);
    let job_command = translated.as_str();
    // Sudo password, asked inside the hub with masking, only if needed.
    let mut password: Option<String> = None;
    if job_command.contains("sudo") {
        let ok = Command::new("sudo").args(["-n", "true"]).output().map(|o| o.status.success()).unwrap_or(false);
        if !ok {
            match prompt_password(cfg, stdout, stdin, &app.name) {
                Some(pw) => password = Some(pw),
                None => return format!("{} cancelled", verb),
            }
        }
    }
    // sudo strips environment variables, so DEBIAN_FRONTEND must be set
    // inside the sudo call or apt can stop and ask questions (e.g. which
    // font hollywood wants) where nobody can see or answer them.
    let command = if password.is_some() {
        job_command.replace("sudo ", "sudo -S -p '' env DEBIAN_FRONTEND=noninteractive ")
    } else {
        job_command.replace("sudo ", "sudo env DEBIAN_FRONTEND=noninteractive ")
    };
    let _ = fs::create_dir_all(cache_dir());
    let log_path = cache_dir().join("install.log");
    let log_file = match fs::File::create(&log_path) {
        Ok(f) => f,
        Err(e) => return format!("could not create install log: {}", e),
    };
    let log_err = match log_file.try_clone() {
        Ok(f) => f,
        Err(e) => return format!("could not create install log: {}", e),
    };
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", &command]);
        c
    } else {
        let mut c = Command::new("bash");
        c.args(["-lc", &command]);
        c
    };
    // Own process group, so cancelling kills apt and everything it spawned.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = match cmd
        .env("DEBIAN_FRONTEND", "noninteractive")
        .stdin(if password.is_some() { std::process::Stdio::piped() } else { std::process::Stdio::null() })
        .stdout(log_file)
        .stderr(log_err)
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return format!("could not start install: {}", e),
    };
    if let (Some(pw), Some(mut child_stdin)) = (&password, child.stdin.take()) {
        let _ = writeln!(child_stdin, "{}", pw);
        let _ = writeln!(child_stdin, "{}", pw);
    }

    // Mini-game loop: catch the falling stars while it installs.
    stty(&["raw", "-echo", "min", "0", "time", "1"]); // 0.1s ticks
    let started = std::time::Instant::now();
    let mut rng: u64 = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x2545F491);
    let mut next_rand = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let mut player_x: i32 = 20;
    let mut stars: Vec<(i32, i32)> = Vec::new();
    let mut score = 0usize;
    let mut tick = 0usize;
    let mut shown_pct = 0usize;
    let mut cancelled = false;
    let status;
    loop {
        match child.try_wait() {
            Ok(Some(s)) => {
                status = s;
                break;
            }
            Ok(None) => {}
            Err(_) => {
                status = child.wait().unwrap_or_else(|_| std::process::exit(1));
                break;
            }
        }
        // Input (non-blocking, 0.1s timeout)
        let mut buf = [0u8; 16];
        if let Ok(n) = stdin.read(&mut buf) {
            if n > 0 {
                let keys = &buf[..n];
                if keys == b"\x1b" || keys == b"\x03" {
                    // Esc / Ctrl+C stops the install.
                    cancelled = true;
                    let pid = child.id();
                    if cfg!(windows) {
                        let _ = Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).status();
                    } else {
                        let _ = Command::new("kill").args(["-TERM", &format!("-{}", pid)]).status();
                    }
                    let _ = child.kill();
                } else if keys == b"\x1b[D" || keys == b"a" || keys == b"h" {
                    player_x -= 3;
                } else if keys == b"\x1b[C" || keys == b"d" || keys == b"l" {
                    player_x += 3;
                }
            }
        }
        tick += 1;
        let (rows, cols) = term_size();
        let game_w = cols.saturating_sub(6).max(20) as i32;
        let game_h = rows.saturating_sub(11).max(5) as i32;
        player_x = player_x.clamp(0, game_w - 5);
        if tick % 3 == 0 {
            stars.push(((next_rand() % game_w as u64) as i32, 0));
        }
        // Stars fall every tick (twice as fast as before), and get a
        // little faster still as your score climbs.
        for star in stars.iter_mut() {
            star.1 += 1;
            if score >= 10 && tick % 2 == 0 {
                star.1 += 1;
            }
        }
        stars.retain(|(x, y)| {
            if *y >= game_h - 1 {
                if (*x - (player_x + 2)).abs() <= 2 {
                    score += 1;
                }
                false
            } else {
                true
            }
        });

        let (reported, stage) = install_progress(&log_path);
        let elapsed = started.elapsed().as_secs();
        // Realistic bar, same rules as the hub update: use the %/stage
        // the log reports, creep slowly while it is quiet, and never
        // loop or go backwards. 100% only when the job actually ends.
        let estimated = (95.0 * (1.0 - (-(elapsed as f64) / 20.0).exp())) as usize;
        shown_pct = monotonic(shown_pct, reported.unwrap_or(0).max(estimated));
        if tick % 20 == 0 && shown_pct < 95 {
            shown_pct += 1;
        }
        let pct = shown_pct;
        let bar_w = 40usize.min(cols.saturating_sub(20));
        let filled = bar_w * pct / 100;
        let bar = format!("{}{}{}{}", colour_code("green"), "█".repeat(filled), DIM, "░".repeat(bar_w - filled));
        let pct_text = format!(" {}%", pct);

        let b = borders(&cfg.border_style);
        let bc = colour_code(&cfg.border_colour);
        let inner = cols.saturating_sub(2);
        let mut lines: Vec<String> = Vec::new();
        lines.push(format!("{}{}{}{}{}", bc, b.tl, b.h.repeat(inner), b.tr, RESET));
        let row = |content: String| format!("{}{}{}{}{}{}", bc, b.v, RESET, pad_to(content, inner), bc, b.v.to_string() + RESET);
        lines.push(row(format!(
            "  {}{}{}{} {}{}   {}{}s{}",
            colour_code(&cfg.title_colour), BOLD, UNDERLINE, verb, app.name, RESET, DIM, elapsed, RESET
        )));
        lines.push(row(format!("  {} {}{}  {}", bar, RESET, pct_text, stage)));
        lines.push(row(format!(
            "  {}Catch the stars! ←/→ or a/d to move · Esc stops the install · score {}{}",
            DIM, score, RESET
        )));
        lines.push(row(String::new()));
        for y in 0..game_h {
            let mut line = vec![' '; game_w as usize];
            for (x, sy) in &stars {
                if *sy == y && *x >= 0 && (*x as usize) < line.len() {
                    line[*x as usize] = '*';
                }
            }
            if y == game_h - 1 {
                for (i, ch) in "[===]".chars().enumerate() {
                    let pos = player_x as usize + i;
                    if pos < line.len() {
                        line[pos] = ch;
                    }
                }
            }
            let text: String = line.into_iter().collect();
            lines.push(row(format!("  {}{}{}", colour_code("yellow"), text, RESET)));
        }
        while lines.len() < rows.saturating_sub(1) {
            lines.push(row(String::new()));
        }
        lines.push(format!("{}{}{}{}{}", bc, b.bl, b.h.repeat(inner), b.br, RESET));
        lines.truncate(rows);
        let _ = write!(stdout, "{}", with_background(cfg, format!("\x1b[H{}", lines.join("\r\n"))));
        let _ = stdout.flush();
    }
    stty(&["raw", "-echo", "-ixon", "min", "0", "time", "10"]); // back to 1s ticks

    if cancelled {
        format!("{} {} stopped — nothing was added to Home · mini-game score {}", app.name, verb.to_lowercase(), score)
    } else if status.success() && verb == "Uninstalling" {
        let path = apps_conf_path();
        let existing = fs::read_to_string(&path).unwrap_or_default();
        let kept: Vec<&str> = existing.lines().filter(|l| {
            let parts: Vec<&str> = l.split('|').map(|s| s.trim()).collect();
            !(parts.len() >= 2 && parts[0] == (app.key as char).to_string() && parts[1] == app.name)
        }).collect();
        let _ = fs::write(&path, kept.join("\n") + "\n");
        format!("{} uninstalled ✓ package and Home entry removed · mini-game score {}", app.name, score)
    } else if status.success() {
        let path = apps_conf_path();
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let existing = fs::read_to_string(&path).unwrap_or_default();
        let home_key = free_key(cfg, app);
        let line = format!(
            "{} | {} | {} | {} | {:x} | {} | {}{}",
            home_key as char, app.name, app.desc, app.run, app.icon as u32, app.colour, app.pause,
            if app.badge { " | legend".to_string() } else if !app.author.is_empty() { format!(" | community:{}", app.author) } else { String::new() }
        );
        if !existing.lines().any(|l| l.trim() == line) {
            let mut text = existing;
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&line);
            text.push('\n');
            let _ = fs::write(&path, text);
        }
        if app.installed() && verb == "Updating" {
            format!("{} updated ✓ latest version, no uninstall needed · mini-game score {}", app.name, score)
        } else if app.installed() {
            format!("{} installed ✓ press {} on Home · mini-game score {}", app.name, home_key as char, score)
        } else {
            format!("{} install ran, but '{}' is not on PATH yet · score {}", app.name, app.run_cmd(), score)
        }
    } else {
        format!(
            "{} {} failed — open Shell (s) if you want to run it yourself · log: {}",
            app.name,
            verb.to_lowercase(),
            log_path.display()
        )
    }
}

/// Make sure tmux has the Ctrl+B H escape binding, so the user never has
/// to edit ~/.tmux.conf themselves. Runs once per hub start, only inside tmux.
fn ensure_escape_binding() {
    if env::var_os("TMUX").is_none() || cfg!(windows) {
        return;
    }
    let conf = home().join(".tmux.conf");
    let text = fs::read_to_string(&conf).unwrap_or_default();
    if text.contains("pkill -USR1 -x hub") {
        return;
    }
    let line = "\n# Legend Hub escape hatch: Ctrl+B H returns to the hub\nbind H run-shell \"pkill -USR1 -x hub\"\n";
    if fs::write(&conf, text + line).is_ok() {
        let _ = Command::new("tmux").args(["source-file", &conf.display().to_string()]).status();
    }
}

fn main() {
    #[cfg(unix)]
    install_escape_handler();
    ensure_escape_binding();
    let mut cfg = load_config();
    let mut tools = load_tools(&cfg);
    let mut apps = load_catalog();
    let mut state = State {
        screen: Screen::Home,
        sel: 0,
        cat_sel: 0,
        store_sel: 0,
        status: String::new(),
        search: None,
        confirm: None,
        confirm_action: None,
        browser_url: String::new(),
        browser_lines: Vec::new(),
        browser_links: Vec::new(),
        browser_scroll: 0,
        browser_history: Vec::new(),
        browser_input: None,
        edit_mode: false,
        assign_key: false,
        folder_sel: 0,
        folder_input: None,
        theme_row: 0,
        theme_backup: None,
    };
    let mut stdout = io::stdout();
    let mut stdin = io::stdin();

    enter_screen(&mut stdout);
    show_splash(&cfg, &mut stdout, &mut stdin);
    if cfg.update_on_start {
        state.status = refresh_repo(&cfg, &mut stdout, &mut stdin);
        apps = load_catalog();
    }
    let (mut time, mut date) = clock(&cfg);
    let draw = |stdout: &mut io::Stdout, cfg: &Config, tools: &[Tool], apps: &[StoreApp], state: &State, time: &str, date: &str| {
        let _ = write!(stdout, "{}", render(cfg, tools, apps, state, time, date));
        let _ = stdout.flush();
    };
    draw(&mut stdout, &cfg, &tools, &apps, &state, &time, &date);

    let mut buf = [0u8; 64];
    loop {
        let n = match stdin.read(&mut buf) {
            Ok(n) => n,
            Err(_) => break,
        };
        if n == 0 {
            let (t, d) = clock(&cfg);
            if t != time {
                time = t;
                date = d;
                draw(&mut stdout, &cfg, &tools, &apps, &state, &time, &date);
            }
            continue;
        }
        let keys = &buf[..n];

        // Ctrl+Q / Ctrl+C always quit, whatever screen or mode we're in.
        if keys == [cfg.quit_key & 0x1f] || keys == b"\x03" {
            break;
        }

        // Confirmation prompt eats the next key.
        if state.confirm.is_some() {
            let action = state.confirm_action.take();
            state.confirm = None;
            if keys == b"y" {
                match action {
                    Some(ConfirmAction::Install(app)) => {
                        state.status = install_app(&cfg, &mut stdout, &mut stdin, &app);
                        tools = load_tools(&cfg);
                    }
                    Some(ConfirmAction::UpdateApp(app)) => {
                        state.status = update_app(&cfg, &mut stdout, &mut stdin, &app);
                        tools = load_tools(&cfg);
                    }
                    Some(ConfirmAction::Uninstall(app)) => {
                        match uninstall_command(&app) {
                            Some(cmd) => {
                                state.status = job_app(&cfg, &mut stdout, &mut stdin, &app, &cmd, "Uninstalling");
                                tools = load_tools(&cfg);
                            }
                            None => state.status = format!("No automatic uninstall for {} — press d to remove from Home, or use Shell", app.name),
                        }
                    }
                    Some(ConfirmAction::SelfUpdate) => {
                        state.status = self_update(&cfg, &mut stdout, &mut stdin);
                    }
                    None => {}
                }
            } else {
                state.status = "Cancelled".into();
            }
            draw(&mut stdout, &cfg, &tools, &apps, &state, &time, &date);
            continue;
        }

        // Folder path typing mode.
        if state.folder_input.is_some() {
            match keys {
                b"\x1b" => state.folder_input = None,
                b"\x7f" | b"\x08" => {
                    if let Some(q) = &mut state.folder_input {
                        q.pop();
                    }
                }
                _ => {
                    let mut entered = false;
                    for &byte in keys {
                        if byte == b'\r' || byte == b'\n' {
                            entered = true;
                        } else if byte >= 0x20 && byte < 0x7f {
                            if let Some(q) = &mut state.folder_input {
                                q.push(byte as char);
                            }
                        }
                    }
                    if entered {
                        let input = state.folder_input.take().unwrap_or_default();
                        let path = expand_home(input.trim());
                        if path.is_dir() {
                            let _ = env::set_current_dir(&path);
                            state.folder_sel = 0;
                            state.status = format!("Now in {} ✓", path.display());
                        } else {
                            state.status = format!("Not a folder: {}", input.trim());
                        }
                    }
                }
            }
            draw(&mut stdout, &cfg, &tools, &apps, &state, &time, &date);
            continue;
        }

        // Browser address/search typing mode.
        if state.browser_input.is_some() {
            match keys {
                b"\x1b" => state.browser_input = None,
                b"\x7f" | b"\x08" => {
                    if let Some(q) = &mut state.browser_input {
                        q.pop();
                    }
                }
                _ => {
                    let mut entered = false;
                    for &byte in keys {
                        if byte == b'\r' || byte == b'\n' {
                            entered = true;
                        } else if byte >= 0x20 && byte < 0x7f {
                            if let Some(q) = &mut state.browser_input {
                                q.push(byte as char);
                            }
                        }
                    }
                    if entered {
                        let input = state.browser_input.take().unwrap_or_default();
                        if !input.trim().is_empty() {
                            if !state.browser_url.is_empty() {
                                state.browser_history.push(state.browser_url.clone());
                            }
                            let (url, lines, links, err) = fetch_page(&cfg, &mut stdout, &input);
                            state.browser_url = url;
                            state.browser_lines = lines;
                            state.browser_links = links;
                            state.browser_scroll = 0;
                            state.status = err;
                        }
                    }
                }
            }
            draw(&mut stdout, &cfg, &tools, &apps, &state, &time, &date);
            continue;
        }

        // Search typing mode.
        if state.search.is_some() {
            match keys {
                b"\x1b" => {
                    state.search = None;
                    state.sel = 0;
                    state.store_sel = 0;
                }
                b"\r" | b"\n" => {
                    state.search = Some(state.search.take().unwrap_or_default());
                    // Enter exits typing but keeps the filter; Esc clears it.
                    // Mark kept filter by leaving search set and using a flag via status.
                    state.status = "Filter on — Esc clears it".into();
                    // Switch to a kept-filter state: reuse search, but stop eating keys
                    // by moving the query into status handling below.
                    let q = state.search.take().unwrap_or_default();
                    state.search = Some(format!("\u{1}{}", q));
                }
                b"\x7f" | b"\x08" => {
                    if let Some(q) = &mut state.search {
                        q.pop();
                    }
                    state.sel = 0;
                    state.store_sel = 0;
                }
                _ => {
                    // Handle a whole chunk (fast typing / paste) at once.
                    let mut entered = false;
                    for &byte in keys {
                        if byte == b'\r' || byte == b'\n' {
                            entered = true;
                        } else if byte >= 0x20 && byte < 0x7f {
                            if let Some(q) = &mut state.search {
                                q.push(byte as char);
                            }
                        }
                    }
                    state.sel = 0;
                    state.store_sel = 0;
                    if entered {
                        let q = state.search.take().unwrap_or_default();
                        state.search = Some(format!("\u{1}{}", q));
                        state.status = "Filter on — Esc clears it".into();
                    }
                }
            }
            draw(&mut stdout, &cfg, &tools, &apps, &state, &time, &date);
            continue;
        }
        // Kept filter (starts with \u{1}): Esc clears, other keys act normally.
        let kept_filter = state.search.as_deref().map(|q| q.starts_with('\u{1}')).unwrap_or(false);
        if kept_filter && keys == b"\x1b" {
            state.search = None;
            state.status.clear();
            draw(&mut stdout, &cfg, &tools, &apps, &state, &time, &date);
            continue;
        }
        let effective_search: Option<String> = state
            .search
            .as_ref()
            .map(|q| q.trim_start_matches('\u{1}').to_string());

        let cats = categories(&apps);
        match state.screen {
            Screen::Home => {
                if state.assign_key {
                    state.assign_key = false;
                    if keys != b"\x1b" && n == 1 && keys[0] >= 0x21 && keys[0] < 0x7f {
                        let new_key = keys[0];
                        let reserved = [b'j', b'k', b'q']; // q is Exit
                        if reserved.contains(&new_key) {
                            state.status = format!("'{}' is reserved, pick another key", new_key as char);
                        } else if state.sel < tools.len() && tools[state.sel].cmd == "__exit" {
                            state.status = "Exit always stays on q".into();
                        } else if state.sel < tools.len() {
                            // Steal the key from whoever had it, so keys stay unique.
                            for other in tools.iter_mut() {
                                if other.key == new_key {
                                    other.key = b'-';
                                }
                            }
                            tools[state.sel].key = new_key;
                            save_order_and_keys(&tools);
                            state.status = format!("{} is now [{}] ✓", tools[state.sel].name, new_key as char);
                        }
                    }
                } else if state.edit_mode {
                    match keys {
                        b"\x1b" | b"\r" | b"\n" | b"e" | b"r" => {
                            state.edit_mode = false;
                            save_order_and_keys(&tools);
                            state.status = "Order and keys saved ✓".into();
                        }
                        b"\x1b[A" | b"k" => {
                            if !tools.is_empty() {
                                state.sel = (state.sel + tools.len() - 1) % tools.len();
                            }
                        }
                        b"\x1b[B" | b"j" => {
                            if !tools.is_empty() {
                                state.sel = (state.sel + 1) % tools.len();
                            }
                        }
                        b"[" | b"\x1b[1;2A" => {
                            if state.sel > 0 {
                                tools.swap(state.sel, state.sel - 1);
                                state.sel -= 1;
                                save_order_and_keys(&tools);
                            }
                        }
                        b"]" | b"\x1b[1;2B" => {
                            if state.sel + 1 < tools.len() {
                                tools.swap(state.sel, state.sel + 1);
                                state.sel += 1;
                                save_order_and_keys(&tools);
                            }
                        }
                        b"c" => state.assign_key = true,
                        _ => {}
                    }
                } else if keys == [cfg.edit_key & 0x1f] {
                    state.edit_mode = true;
                    state.search = None;
                    state.status = "Edit mode: [ ] move, c change key".into();
                } else {
                let visible_len = filtered_tools(&tools, &effective_search).len();
                if keys == b"\x1b[A" || keys == b"k" {
                    if visible_len > 0 {
                        state.sel = (state.sel + visible_len - 1) % visible_len;
                    }
                } else if keys == b"\x1b[B" || keys == b"j" {
                    if visible_len > 0 {
                        state.sel = (state.sel + 1) % visible_len;
                    }
                } else if keys == b"\x18" || keys == b"\x1b[3~" || keys == b"\x7f" || keys == b"\x08" {
                    // Ctrl+X remove selected app from Home (not uninstall)
                    let visible = filtered_tools(&tools, &effective_search);
                    if let Some(tool) = visible.get(state.sel) {
                        if tool.cmd == "__exit" {
                            state.status = "Exit stays put — q always gets you out".into();
                        } else {
                        let name = tool.name.clone();
                        remove_from_home(&name);
                        tools = load_tools(&cfg);
                        state.sel = 0;
                        state.status = format!("Removed {} from Home — re-add it from the Store with a", name);
                        }
                    }
                } else if keys == [cfg.quit_key & 0x1f] || keys == b"\x03" {
                    break;
                } else if keys == b"\t" || keys == [cfg.store_key & 0x1f] {
                    state.screen = Screen::Store;
                    state.store_sel = 0;
                    if cfg.update_store_on_open {
                        state.status = refresh_repo(&cfg, &mut stdout, &mut stdin);
                        apps = load_catalog();
                    }
                } else if keys == [cfg.update_key & 0x1f] {
                    state.status = refresh_repo(&cfg, &mut stdout, &mut stdin);
                    apps = load_catalog();
                    if let Some(v) = repo_version() {
                        if v != VERSION {
                            state.confirm = Some(format!("Hub update {} available (you have {}). Build and restart?", v, VERSION));
                            state.confirm_action = Some(ConfirmAction::SelfUpdate);
                        } else {
                            state.status = format!("Catalog updated ✓ hub is up to date (v{})", VERSION);
                        }
                    }
                } else if keys == [cfg.search_key & 0x1f] {
                    state.search = Some(String::new());
                    state.sel = 0;
                } else if keys == b"\x05" {
                    // Ctrl+E apps
                    state.status = edit_file(
                        &cfg,
                        &mut stdout,
                        &apps_conf_path(),
                        "# Legend Hub extra apps, one per line:\n# key | name | description | command | icon-hex | colour\n# x | Python | repl | python3 | e73c | blue\n",
                    );
                    tools = load_tools(&cfg);
                    state.sel = 0;
                } else if keys == b"\x07" {
                    // Ctrl+G config
                    state.status = edit_file(&cfg, &mut stdout, &hub_conf_path(), DEFAULT_HUB_CONF);
                    cfg = load_config();
                    tools = load_tools(&cfg);
                    state.sel = 0;
                    if state.status.is_empty() {
                        state.status = "Config reloaded ✓".into();
                    }
                } else if keys == b"\x0c" {
                    // Ctrl+L: design your ASCII logo, then preview the splash.
                    state.status = edit_file(&cfg, &mut stdout, &logo_path(), DEFAULT_LOGO);
                    let mut preview = cfg.clone();
                    preview.show_splash = true;
                    preview.splash_seconds = 0;
                    show_splash(&preview, &mut stdout, &mut stdin);
                    if state.status.is_empty() {
                        state.status = "Logo saved ✓".into();
                    }
                } else if keys == b"\x0e" {
                    // Ctrl+N: nerd -> ascii -> none icons, for terminals without a Nerd Font.
                    cfg.icon_mode = match cfg.icon_mode.as_str() {
                        "nerd" => "ascii".into(),
                        "ascii" => "none".into(),
                        _ => "nerd".into(),
                    };
                    save_config_values(&[("icon_mode", &cfg.icon_mode.clone())]);
                    state.status = format!("Icons: {} ✓", cfg.icon_mode);
                } else if keys == b"\x19" {
                    // Ctrl+Y: theme menu with live preview.
                    state.theme_backup = Some(cfg.clone());
                    state.theme_row = THEMES.iter().position(|t| *t == cfg.theme).unwrap_or(THEMES.len());
                    state.screen = Screen::Theme;
                } else if keys == b"\x04" {
                    // Ctrl+D: developer place — how other devs add apps.
                    state.screen = Screen::Developer;
                } else if keys == [cfg.folders_key & 0x1f] {
                    state.screen = Screen::Folders;
                    state.folder_sel = 0;
                } else if keys == b"\r" || keys == b"\n" {
                    let visible = filtered_tools(&tools, &effective_search);
                    if let Some(t) = visible.get(state.sel).cloned() {
                        if t.cmd == "__exit" {
                            break;
                        } else if t.cmd == "__browser" {
                            state.screen = Screen::Browser;
                            if state.browser_lines.is_empty() {
                                state.browser_input = Some(String::new());
                            }
                        } else if which(&t.cmd) {
                            state.status = run_cooked(&mut stdout, &t.cmd, &t.args, t.pause);
                        } else {
                            state.status = format!("{} is not installed — find it in the Store ({})", t.cmd, cfg.store_key as char);
                        }
                    }
                } else if n == 1 {
                    if let Some(i) = tools.iter().position(|t| t.key == keys[0]) {
                        let t = tools[i].clone();
                        if t.cmd == "__exit" {
                            break;
                        } else if t.cmd == "__browser" {
                            state.screen = Screen::Browser;
                            if state.browser_lines.is_empty() {
                                state.browser_input = Some(String::new());
                            }
                        } else if which(&t.cmd) {
                            state.status = run_cooked(&mut stdout, &t.cmd, &t.args, t.pause);
                        } else {
                            state.status = format!("{} is not installed — find it in the Store ({})", t.cmd, cfg.store_key as char);
                        }
                    }
                }
                }
            }
            Screen::Store => {
                let visible = store_visible(&apps, &cats, state.cat_sel, &effective_search);
                let visible_len = visible.len();
                if keys == b"\x1b[A" || keys == b"k" {
                    if visible_len > 0 {
                        state.store_sel = (state.store_sel + visible_len - 1) % visible_len;
                    }
                } else if keys == b"\x1b[B" || keys == b"j" {
                    if visible_len > 0 {
                        state.store_sel = (state.store_sel + 1) % visible_len;
                    }
                } else if keys == b"\x1b[D" || keys == b"h" {
                    if !cats.is_empty() {
                        state.cat_sel = (state.cat_sel + cats.len() - 1) % cats.len();
                        state.store_sel = 0;
                    }
                } else if keys == b"\x1b[C" || keys == b"l" {
                    if !cats.is_empty() {
                        state.cat_sel = (state.cat_sel + 1) % cats.len();
                        state.store_sel = 0;
                    }
                } else if keys == b"\x03" {
                    break;
                } else if keys == b"\t" || keys == b"q" || keys == [cfg.store_key & 0x1f] || keys == b"\x1b" {
                    // q in the Store goes Home — it must not close the whole hub.
                    state.screen = Screen::Home;
                } else if keys == [cfg.update_key & 0x1f] {
                    state.status = refresh_repo(&cfg, &mut stdout, &mut stdin);
                    apps = load_catalog();
                    state.store_sel = 0;
                } else if keys == [cfg.search_key & 0x1f] {
                    state.search = Some(String::new());
                    state.store_sel = 0;
                } else if keys == b"\x05" {
                    state.status = edit_file(&cfg, &mut stdout, &apps_conf_path(), "# Legend Hub extra apps\n");
                    tools = load_tools(&cfg);
                } else if keys == b"\x07" {
                    state.status = edit_file(&cfg, &mut stdout, &hub_conf_path(), DEFAULT_HUB_CONF);
                    cfg = load_config();
                    tools = load_tools(&cfg);
                } else if keys == [cfg.app_update_key] {
                    if let Some(app) = visible.get(state.store_sel).map(|a| (*a).clone()) {
                        if !app.installed() {
                            state.status = format!("{} is not installed yet — Enter installs it", app.name);
                        } else {
                            state.confirm = Some(format!("Update {} to the latest version? No uninstall needed.", app.name));
                            state.confirm_action = Some(ConfirmAction::UpdateApp(app));
                        }
                    }
                } else if keys == b"x" {
                    if let Some(app) = visible.get(state.store_sel).map(|a| (*a).clone()) {
                        if !app.installed() {
                            state.status = format!("{} is not installed", app.name);
                        } else if uninstall_command(&app).is_none() {
                            state.status = format!("No automatic uninstall for {} — press d to remove from Home, or use Shell", app.name);
                        } else {
                            state.confirm = Some(format!("Uninstall {}? The package and its Home entry will be removed.", app.name));
                            state.confirm_action = Some(ConfirmAction::Uninstall(app));
                        }
                    }
                } else if keys == b"a" {
                    if let Some(app) = visible.get(state.store_sel).map(|a| (*a).clone()) {
                        if add_to_home(&cfg, &app) {
                            tools = load_tools(&cfg);
                            state.status = format!("{} added to Home ✓", app.name);
                        } else {
                            state.status = format!("{} is already on Home", app.name);
                        }
                    }
                } else if keys == b"d" {
                    if let Some(app) = visible.get(state.store_sel).map(|a| (*a).clone()) {
                        let path = apps_conf_path();
                        let existing = fs::read_to_string(&path).unwrap_or_default();
                        let kept: Vec<&str> = existing
                            .lines()
                            .filter(|l| {
                                let parts: Vec<&str> = l.split('|').map(|s| s.trim()).collect();
                                !(parts.len() >= 2 && parts[0] == (app.key as char).to_string() && parts[1] == app.name)
                            })
                            .collect();
                        if kept.len() != existing.lines().count() {
                            let _ = fs::write(&path, kept.join("\n") + "\n");
                            tools = load_tools(&cfg);
                            state.status = format!("{} removed from Home (package kept)", app.name);
                        } else {
                            state.status = format!("{} is not on Home", app.name);
                        }
                    }
                } else if keys == b"\r" || keys == b"\n" {
                    if let Some(app) = visible.get(state.store_sel).map(|a| (*a).clone()) {
                        if app.installed() {
                            let added = add_to_home(&cfg, &app);
                            if added { tools = load_tools(&cfg); }
                            let mut parts = app.run.split_whitespace();
                            let cmd = parts.next().unwrap_or("").to_string();
                            let args: Vec<String> = parts.map(|a| a.to_string()).collect();
                            state.status = run_cooked(&mut stdout, &cmd, &args, app.pause);
                            if added && state.status.is_empty() {
                                state.status = format!("{} added to Home ✓", app.name);
                            }
                        } else if cfg.confirm_install {
                            state.confirm = Some(if app.author.is_empty() {
                                format!("Install {}?", app.name)
                            } else {
                                format!("⚠ NOT VERIFIED community app by {}. Install {} at your own risk?", app.author, app.name)
                            });
                            state.confirm_action = Some(ConfirmAction::Install(app));
                        } else {
                            state.status = install_app(&cfg, &mut stdout, &mut stdin, &app);
                            tools = load_tools(&cfg);
                        }
                    }
                }
            }
            Screen::Browser => {
                if keys == b"\x1b[A" || keys == b"k" {
                    state.browser_scroll = state.browser_scroll.saturating_sub(1);
                } else if keys == b"\x1b[B" || keys == b"j" {
                    state.browser_scroll = (state.browser_scroll + 1).min(state.browser_lines.len().saturating_sub(1));
                } else if keys == b"\x1b[5~" {
                    state.browser_scroll = state.browser_scroll.saturating_sub(15);
                } else if keys == b"\x1b[6~" || keys == b" " {
                    state.browser_scroll = (state.browser_scroll + 15).min(state.browser_lines.len().saturating_sub(1));
                } else if keys == b"g" {
                    state.browser_scroll = 0;
                } else if keys == b"\x1b[F" || keys == b"\x1b[4~" {
                    // End key: jump to bottom (no capital shortcuts).
                    state.browser_scroll = state.browser_lines.len().saturating_sub(1);
                } else if keys == b"\x03" {
                    break;
                } else if keys == b"\t" || keys == b"q" || keys == b"\x1b" {
                    // q in the Browser goes Home too.
                    state.screen = Screen::Home;
                } else if keys == [cfg.browser_key] {
                    state.browser_input = Some(String::new());
                } else if keys == [cfg.browser_external_key] {
                    // Open current page in the real browser (ChromeOS Chrome via xdg-open).
                    if !state.browser_url.is_empty() {
                        let opener = first_of(&["garcon-url-handler", "xdg-open"]);
                        state.status = run_cooked(&mut stdout, opener, &[state.browser_url.clone()], false);
                        if state.status.is_empty() {
                            state.status = "Opened in Chrome ✓".into();
                        }
                    }
                } else if keys == b"b" || keys == b"\x1b[D" {
                    if let Some(prev) = state.browser_history.pop() {
                        let (url, lines, links, err) = fetch_page(&cfg, &mut stdout, &prev);
                        state.browser_url = url;
                        state.browser_lines = lines;
                        state.browser_links = links;
                        state.browser_scroll = 0;
                        state.status = err;
                    } else {
                        state.status = "No page to go back to".into();
                    }
                } else if keys == b"r" {
                    if !state.browser_url.is_empty() {
                        let current = state.browser_url.clone();
                        let (url, lines, links, err) = fetch_page(&cfg, &mut stdout, &current);
                        state.browser_url = url;
                        state.browser_lines = lines;
                        state.browser_links = links;
                        state.status = err;
                    }
                } else if n == 1 && (b'1'..=b'9').contains(&keys[0]) {
                    let idx = (keys[0] - b'1') as usize;
                    if let Some((_text, url)) = state.browser_links.get(idx).cloned() {
                        if !state.browser_url.is_empty() {
                            state.browser_history.push(state.browser_url.clone());
                        }
                        let (url, lines, links, err) = fetch_page(&cfg, &mut stdout, &url);
                        state.browser_url = url;
                        state.browser_lines = lines;
                        state.browser_links = links;
                        state.browser_scroll = 0;
                        state.status = err;
                    }
                }
            }
            Screen::Theme => {
                let total = THEMES.len() + 3;
                if keys == b"\x1b[A" || keys == b"k" {
                    state.theme_row = (state.theme_row + total - 1) % total;
                } else if keys == b"\x1b[B" || keys == b"j" {
                    state.theme_row = (state.theme_row + 1) % total;
                } else if keys == b"\x1b" || keys == b"q" {
                    if let Some(backup) = state.theme_backup.take() {
                        cfg = backup;
                    }
                    state.screen = Screen::Home;
                    state.status = "Theme unchanged".into();
                } else if keys == b"\r" || keys == b"\n" {
                    save_config_values(&[
                        ("theme", &cfg.theme.clone()),
                        ("background_colour", &cfg.background_colour.clone()),
                        ("primary_colour", &cfg.primary_colour.clone()),
                        ("secondary_colour", &cfg.secondary_colour.clone()),
                    ]);
                    state.theme_backup = None;
                    state.screen = Screen::Home;
                    state.status = format!("Theme saved: {} · {} / {} / {} ✓", cfg.theme, cfg.background_colour, cfg.primary_colour, cfg.secondary_colour);
                } else if keys == b"\x1b[C" || keys == b"l" || keys == b"\x1b[D" || keys == b"h" {
                    let dir: i32 = if keys == b"\x1b[C" || keys == b"l" { 1 } else { -1 };
                    if state.theme_row < THEMES.len() {
                        let idx = (state.theme_row as i32 + dir).rem_euclid(THEMES.len() as i32) as usize;
                        state.theme_row = idx;
                        cfg.theme = THEMES[idx].to_string();
                        apply_theme(&mut cfg);
                    } else {
                        cfg.theme = "custom".into();
                        let current = match state.theme_row {
                            x if x == THEMES.len() => cfg.background_colour.clone(),
                            x if x == THEMES.len() + 1 => cfg.primary_colour.clone(),
                            _ => cfg.secondary_colour.clone(),
                        };
                        let idx = PALETTE.iter().position(|c| *c == current).unwrap_or(0);
                        let next = PALETTE[(idx as i32 + dir).rem_euclid(PALETTE.len() as i32) as usize].to_string();
                        match state.theme_row {
                            x if x == THEMES.len() => cfg.background_colour = next,
                            x if x == THEMES.len() + 1 => cfg.primary_colour = next,
                            _ => cfg.secondary_colour = next,
                        }
                        apply_theme(&mut cfg);
                    }
                }
            }
            Screen::Developer => {
                if keys == b"q" || keys == b"\x1b" || keys == b"\t" {
                    state.screen = Screen::Home;
                }
            }
            Screen::Folders => {
                let entries = folder_entries();
                if keys == b"\x1b[A" || keys == b"k" {
                    if !entries.is_empty() {
                        state.folder_sel = (state.folder_sel + entries.len() - 1) % entries.len();
                    }
                } else if keys == b"\x1b[B" || keys == b"j" {
                    if !entries.is_empty() {
                        state.folder_sel = (state.folder_sel + 1) % entries.len();
                    }
                } else if keys == b"\x03" {
                    break;
                } else if keys == b"q" || keys == b"\x1b" || keys == b"\t" {
                    state.screen = Screen::Home;
                } else if keys == b" " {
                    state.screen = Screen::Home;
                    if let Ok(cwd) = env::current_dir() {
                        state.status = format!("Now in {} ✓", cwd.display());
                    }
                } else if keys == b"i" {
                    state.folder_input = Some(String::new());
                } else if keys == b"~" {
                    let _ = env::set_current_dir(home());
                    state.folder_sel = 0;
                } else if keys == b"\x7f" || keys == b"\x08" {
                    if let Ok(cwd) = env::current_dir() {
                        if let Some(parent) = cwd.parent() {
                            let _ = env::set_current_dir(parent);
                            state.folder_sel = 0;
                        }
                    }
                } else if keys == b"\r" || keys == b"\n" || keys == b"l" || keys == b"\x1b[C" {
                    if let Some(path) = entries.get(state.folder_sel) {
                        if env::set_current_dir(path).is_ok() {
                            state.folder_sel = 0;
                            state.status = format!("Now in {} ✓", path.display());
                        }
                    }
                }
            }
        }
        let (t, d) = clock(&cfg);
        time = t;
        date = d;
        draw(&mut stdout, &cfg, &tools, &apps, &state, &time, &date);
    }
    leave_screen(&mut stdout);
}

#[cfg(test)]
mod progress_tests {
    use super::{git_progress, last_percent, monotonic};

    #[test]
    fn git_phases_map_onto_one_bar() {
        assert_eq!(git_progress("Receiving objects:  50% (10/20)"), Some(40));
        // Resolving starts after Receiving hits 100% — the bar must not
        // fall back to near zero.
        let log = "Receiving objects: 100% (20/20)\nResolving deltas:  10% (2/20)";
        assert_eq!(git_progress(log), Some(72));
        assert_eq!(git_progress("Resolving deltas: 100% (20/20)"), Some(99));
        assert_eq!(git_progress("Already up to date."), None);
    }

    #[test]
    fn bar_never_goes_backwards() {
        assert_eq!(monotonic(72, 10), 72);
        assert_eq!(monotonic(40, 55), 55);
        assert_eq!(monotonic(0, 100), 99);
    }

    #[test]
    fn last_percent_wins() {
        assert_eq!(last_percent("Progress: [ 10%] then [ 57%]"), Some(57));
        assert_eq!(last_percent("no numbers here"), None);
    }
}
