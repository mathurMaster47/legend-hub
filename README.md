# Legend Hub

A fullscreen, fast terminal launcher and app store in one Rust file.
Zero dependencies — no crates to download.

## Run it

```bash
~/hub
```

## First build

```bash
git clone https://github.com/mathurMaster47/legend-hub.git ~/legend-hub
cd ~/legend-hub
rustc -O -C strip=symbols hub.rs -o ~/hub
~/hub
```

If `rustc` is not found: `source ~/.cargo/env`, or install Rust with
`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal`.

## Keys

- `↑`/`↓` or `j`/`k` move · `Enter` open · letter keys jump straight to an app
- `t` or `Tab` — Store / back Home
- In the Store: `←`/`→` or `h`/`l` change category, `Enter` installs (or opens it if installed), `r` updates an installed app to the latest version (no uninstall first), `d` removes it from Home, `x` uninstalls it
- `u` — update catalog from this repo; if a new hub version is here, it
  offers to build and restart into it (the `channel` in config picks the
  branch, a bit like Debian trixie vs stable)
- `/` search · `Esc` clears the filter
- `f` — go to a different folder (browse or type a path); Shell, Ranger and Git then run from there, so Git works in any repo
- `Ctrl+Y opens the theme menu: pick a preset (legend, matrix, sunset, ocean, mono, royal) or choose your own background, primary and secondary colours with a live preview. Enter saves, Esc cancels.
- `o` — built-in text browser: type an address or search, `1`-`9` follow links, `b` back, `x` opens the page in Chrome
- `e` — reorder apps and change their keys right in the hub (`[ ]` move, `c` new key), saved automatically, no config file needed
- `Ctrl+E` — add your own apps (`~/.config/legend-hub/apps.conf`)
- `Ctrl+G` — configure everything (`~/.config/legend-hub/hub.conf`)
- `q` quit (only from Home — in Store/Browser, `q` goes back Home)

Apps that are not installed are hidden by default
(`hide_unavailable = true`), so no greyed-out Music entry.

## The Store and this repo

`catalog.conf` in this repo **is** the store. Add one line and push:

```
category | key | name | description | run command | install command | icon-hex | colour | pause
Games | 1 | nsnake | snake in the terminal | nsnake | sudo apt install -y nsnake | f11b | green | false
```

Every hub clones/pulls this repo into `~/.local/share/legend-hub/repo`,
shows the new app under its category, and on install it asks for
confirmation, then installs behind a progress bar and a mini catch-the-stars
game — no CLI output is shown (output goes to a log file; open Shell if
you want to run an install yourself). It then adds the app to Home.
Only install commands from repos you trust — the hub always shows the
command in the confirmation before running it.

## Updates

Bump `VERSION`, push a new `hub.rs`, and hubs pressing `u` will offer to
build and restart into the new version. Catalog-only changes need no
version bump.

## Config

Everything is in `hub.conf` — splash screen (on/off, seconds, text, colour), title, colours, border style, padding, list
width, what to show/hide, key bindings, repo URL and channel, editor,
weather cache, binary path. See `hub.conf.example`. Changes apply as soon
as you save and exit the editor inside the hub.

In the Store, `r` updates an installed app in place (configurable as `app_update_key`), `d` removes an app from Home (package kept) and `x` uninstalls it — for made-for-Legend-Hub apps that removes their script — quietly behind the progress bar and mini-game.

No Nerd Font? Set `icon_mode = ascii` in hub.conf (or press Ctrl+N in the hub to cycle nerd / ascii / none) and the whole hub uses plain ASCII, so it works in the ChromeOS Terminal too.


## Every OS

Legend Hub runs on **Debian/Ubuntu, Fedora, Arch, openSUSE, Alpine, macOS
and Windows** (normal Command Prompt/PowerShell, no WSL needed). The Store
catalog is written once; install commands are translated automatically to
apt, dnf, pacman, zypper, apk, Homebrew or winget, including package names
that differ between systems.

- Linux/macOS: `./install.sh` then `~/hub`
- Windows: `powershell -ExecutionPolicy Bypass -File install.ps1` then
  `%USERPROFILE%\hub.exe`
- Prebuilt binaries for all three are built by GitHub Actions on every push
  (see the Actions tab artifacts).

Some catalog apps are Linux-only by nature (e.g. hollywood, cava); on
Windows/macOS those installs will simply fail and the hub will say so.
