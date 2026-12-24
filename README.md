# Domodesk

A small desktop app for quick notes and tasks, shared between Windows and macOS
through your own server.

- **`app/`** is the desktop app: Tauri 2, Svelte 5 and TypeScript.
- **`server/`** is the API: Rust (axum) and SQLite.

Press **Ctrl+Alt+N** (Control+Option+N on a Mac) anywhere to write a quick note.
It's saved to disk first and then sent, so it isn't lost if the server is
unreachable. Everything else needs a connection.

Closing the window frees its web engine. The app stays in the tray until you
choose Quit.

## Run the server

Needs Docker and Tailscale.

```sh
cd server
cp .env.example .env   # then fill it in
docker compose up -d --build
```

It speaks plain HTTP, so only ever bind it to a private address such as your
Tailscale IP. The database is copied to `backups/` in your data folder once a day,
and the last 14 copies are kept. Those are on the same disk, so copy them
elsewhere too.

## Install the app

Download the installer for your computer from the
[latest release](../../releases/latest). The Mac version runs on Apple Silicon and
Intel.

They aren't signed with a paid certificate, so the first launch needs a click:

- **Windows:** More info, then Run anyway.
- **macOS:** System Settings, Privacy & Security, then Open Anyway.

Then enter the server address and token in Settings.

When there's a new release, an **Update and restart** button appears in the sidebar.

## Develop

Install [Rust and Tauri's prerequisites](https://tauri.app/start/prerequisites/),
then:

```sh
cd app
pnpm install
pnpm tauri dev
```

Colours, spacing and fonts live in `app/src/app.css`.

## Release a new version

1. Change `version` in `app/src-tauri/Cargo.toml`, run `cargo check` there to update
   the lock file, and commit.
2. Tag it and push: `git tag v0.2.0 && git push origin main v0.2.0`.

GitHub Actions builds, signs and publishes it. Updates are only accepted if they're
signed with the key in the `TAURI_SIGNING_PRIVATE_KEY` secret, so keep a backup of
that key and its password. If they're lost, every computer has to install the next
version by hand.

## Not built yet

- Google Calendar
- Task reminders
- Starting at login
