<img src="brand/icon.svg" alt="" width="72" align="left">

# Axion

A small Windows app that runs your own Discord bot and puts your server on one dashboard.

<br clear="left">

| Tab | What it does |
| --- | --- |
| **Voice** | See everyone in voice. Disconnect, move, server mute, server deafen or time out one person, a selection or a whole channel. Ask someone to reconnect with a message that tags them. |
| **Messages** | Read the last 50 messages of a channel. Send text, embeds, files and replies. Edit or delete the bot's own messages. Save templates. |
| **Sounds** | Play your server's soundboard and your own audio files in voice. The bot joins on the first click, and leaves when the channel is empty or Axion closes. |
| **Mixer** | Set your own volume for each person, or let Auto Mix even them out. Needs the Discord app open. |
| **Settings** | Bot token, keys, themes, updates and an action log. |

The bot runs inside the app. It starts and stops with Axion, has no slash commands, and takes orders only from your window. There is no kick or ban.

## Your bot, your keys

Axion ships without any keys and has no server of its own. Everyone makes their own Discord application and bot, so one install cannot reach another person's bot.

Keys are kept in Windows Credential Manager under your Windows account. They are never written to a file, and are only sent to Discord.

## Install

1. Download `Axion_x.y.z_x64-setup.exe` from [Releases](https://github.com/hasthij/Axion/releases) and run it. The installer has no Microsoft certificate, so SmartScreen may warn about it.
2. Follow the guide that opens on the first run. It covers the same steps as below.

Axion checks for updates when it starts. Each update is verified against a signing key built into the app before it installs.

## Set up the bot

1. Open the [Discord Developer Portal](https://discord.com/developers/applications), press **New Application** and name it.
2. On **Installation**, set the install link to **None** and save.
3. On **Bot**, turn **Public Bot** off and **Message Content Intent** on. Save.
4. On **Bot**, press **Reset Token** and paste the token into Axion.
5. In Axion, press **Add to a server** and pick a server you manage.
6. In the server's **Settings, Roles**, drag the bot's role above the people it should manage.

### Mixer (optional)

1. On **OAuth2**, add the redirect `http://localhost:47831` and save.
2. Copy the **Client ID**, press **Reset Secret**, and paste both into Axion.

If a token or secret ever leaks, reset it on the same page. The old one stops working at once.

## Build

Needs Rust 1.98, Node 22, CMake and the Visual Studio C++ build tools.

```sh
npm ci --prefix ui
./ui/node_modules/.bin/tauri dev
```

Checks:

```sh
npm run check --prefix ui
npm test --prefix ui
cargo clippy --workspace --all-targets
cargo test --workspace
node --test scripts/check-keys.test.mjs
```

Turn on the check that stops a push containing a bot token, a client secret or a signing key:

```sh
git config core.hooksPath .githooks
```

### Release

The version lives in the root `Cargo.toml`. Raise it, commit, then run:

```sh
node scripts/release.mjs --notes "What changed" --publish
```

This needs the private update key at `~/.tauri/axion.key`, which is not in this repository. A fork must make its own key with `tauri signer generate` and replace `pubkey` and the update address in `src-tauri/tauri.conf.json`.

The script stops before publishing if it finds a key in the git history, the app or the installer.

## License

[Apache 2.0](LICENSE)
