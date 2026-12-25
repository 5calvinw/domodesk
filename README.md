# Domodesk

A small desktop app for quick notes, tasks and your Google Calendar, shared between Windows and macOS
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

## Connect Google Calendar

The Calendar page always shows task deadlines. To see and add Google events too,
give your server its own Google client. It's free and only needs doing once:

1. In the [Google Cloud console](https://console.cloud.google.com/), make a project
   and enable the **Google Calendar API**.
2. Open **Google Auth Platform** and set up the app with the audience **External**.
   Under **Audience**, choose **Publish app**. While it's in testing, Google signs you
   out every 7 days.
3. Under **Clients**, create a client of type **Desktop app**. Put its ID and secret
   in `server/.env` as `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET`.
4. Run `docker compose up -d --build` in `server/`.
5. In the app, open Calendar and press **Connect Google Calendar**. Google warns that
   it hasn't verified the app, because it's your own: choose Advanced, then continue,
   and tick both permissions.

One sign-in covers all your computers. It shows the calendars that are ticked in
Google Calendar, and adds events to your main one. Click an event to change or delete
it in Google. Deadlines stay in Domodesk and aren't copied to Google.

The sign-in is kept in `google-token` in your data folder and isn't in the backups.

## Connect an AI agent

Agents that support MCP can list, add, change and delete your tasks, notes and Google
Calendar events. They talk to your server directly, so the app doesn't need to be
open. The agent has to run on a computer in your Tailscale network. For Claude Code:

```sh
claude mcp add --scope user --transport http domodesk http://YOUR_SERVER:8787/mcp \
  --header "Authorization: Bearer YOUR_TOKEN"
```

Other agents need the same address and header. It's the same token the app uses, so
only give it to agents you trust.

## Install the app

Download the installer for your computer from the
[latest release](../../releases/latest). The Mac version needs Apple Silicon
(M1 or newer).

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

- Task reminders
- Starting at login
