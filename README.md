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

Each push to `main` builds installers. Open the latest run under
[Actions](../../actions) and download the one for your computer.

They aren't signed with a paid certificate, so the first launch needs a click:

- **Windows:** More info, then Run anyway.
- **macOS:** System Settings, Privacy & Security, then Open Anyway.

Then enter the server address and token in Settings.

## Develop

Install [Rust and Tauri's prerequisites](https://tauri.app/start/prerequisites/),
then:

```sh
cd app
pnpm install
pnpm tauri dev
```

Colours, spacing and fonts live in `app/src/app.css`.

## Not built yet

- Google Calendar
- Task reminders
- Starting at login
