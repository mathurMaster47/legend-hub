# Add your app to the Legend Hub Store

Anyone can add an app. Fork this repo, add **one line** to `catalog.conf`,
run the validator, and open a pull request. Once merged, every Legend Hub
gets your app on its next update (Ctrl+U).

## The catalog line

```
Category | key | Name | description | run command | install command | icon-hex | colour | pause
```

Example:

```
Games | 1 | nsnake | snake in the terminal | nsnake | sudo apt install -y nsnake | f11b | green | false
```

- **Category**: Games, Files, Internet, Music, Media, System, Dev, Fun,
  Chat, Productivity, Network, Security, Science — or propose a new one.
- **key**: one lowercase character. Plain letters belong to apps (the hub
  control bar is Ctrl+letter). Only `j` and `k` are reserved. If your key
  clashes with an app someone already has, the hub picks a free one.
- **run command**: what launches the app, e.g. `htop` or `python3`.
- **install command**: usually `sudo apt install -y <package>`. The package
  must really exist in Debian trixie. Installs run silently behind a
  progress bar, so they must never stop to ask questions.
- **icon-hex**: a Nerd Font codepoint in hex, e.g. `f11b` for a gamepad.
- **colour**: cyan, green, yellow, magenta, orange, white, blue or red.
- **pause**: `true` if the app prints and exits (hub waits for Enter),
  `false` for full-screen apps that quit by themselves.

## Community apps: author required, not verified

Apps by unknown/community developers must end their catalog line with
`| community:YourName`. **The author name is required — anonymous apps are
not accepted.** Community apps carry a orange **⚠ NOT VERIFIED · by YourName**
badge in the Store and on Home, with this disclaimer shown before install:

> Community app by YourName. Not verified by Legend Hub.
> Install and open at your own risk.

Only the ★ MADE FOR LEGEND HUB badge means we made and checked it ourselves.

## Made your own app?

Put a single dependency-free script in `apps/` (Python is perfect), make the
install command download it to `~/.local/bin`, and end your catalog line
with `| legend` to earn the ★ MADE FOR LEGEND HUB badge:

```
Productivity | m | Focus Timer | pomodoro timer | ~/.local/bin/legend-focus | mkdir -p ~/.local/bin && curl -fsSL https://raw.githubusercontent.com/mathurMaster47/legend-hub/main/apps/legend-focus -o ~/.local/bin/legend-focus && chmod +x ~/.local/bin/legend-focus | f017 | red | false | legend
```

Your app should use lowercase shortcuts, quit with `q`, and work without a
Nerd Font.

## Before you open the pull request

```bash
python3 validate_catalog.py
```

It checks the format, duplicate names, reserved keys and colours.
Terminal apps only — if it needs a GUI, it does not belong in Legend Hub.

## Updating or removing your app

Only the named author can update or remove their own app. The repo owner (mmaster54) can update or remove any app, for example if it is broken or unsafe.

- **Update:** open a pull request changing your catalog line and/or your script in `apps/`. Users get it on Ctrl+U, and press `r` in the Store to update the installed copy.
- **Remove:** open a pull request deleting your catalog line (and your script in `apps/` if you added one). The app disappears from the Store on the next Ctrl+U; people who already installed it can delete it with `x` in the Store.
