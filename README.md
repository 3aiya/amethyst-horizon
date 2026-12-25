# Amethyst Horizon

The build of [Horizon](https://github.com/horizon-rust/horizon) that
[Amethyst Launcher](https://github.com/3aiya/amethyst-launcher) installs. Horizon is made by the
Horizon Team and its contributors; [NOTICE.md](NOTICE.md) says what is changed here, and under
which licence.

This repository holds only the changes, not Horizon itself:

| | |
| --- | --- |
| `patches/` | changes to Horizon's source, applied in name order |
| `crates/client/` | Amethyst Client: the HUD modules, menu, macros, scoreboard and chat tweaks |
| `crates/bridge/` | what Amethyst Client shares with the engine: its switches and the saved logins |
| `icons/` | the game's icon and the watermark |
| `voice.json` | the [Amethyst Voice Chat](https://github.com/3aiya/amethyst-voice-chat) commit built in |
| `scripts/apply.py` | turns Horizon's source into ours |
| `scripts/package.py` | puts our game in Horizon's archive |
| `scripts/release_files.py` | checks Horizon's signature, makes ours |
| `release-key.pub` | the key releases are signed with; the launcher has the same one built in |

## Amethyst Client

[Amethyst Client](https://github.com/3aiya/amethyst-client) is a Fabric mod; `crates/client` is the
same client written again for Horizon. **Right Shift** opens its menu in a world. In the game folder,
its settings are in `horizon-mod-data/amethyst_client/client.json`, and the passwords for the
Amethyst servers' login in `config/amethyst_client/logins.dat`, encrypted for the player's Windows
account.

The mod's accounts, Discord presence and pinned server are not here: the launcher does those.

```sh
cargo test -p amethyst-bridge -p amethyst-client   # in a source tree scripts/apply.py made
```

## Releases

The `build` workflow runs every Saturday, and by hand from the Actions tab. It takes Horizon's
newest Nightly, refuses it unless Horizon's own signature is right, and leaves a **draft** release.
Play the draft, then publish it: the launcher offers the newest published release to players.

It needs the private key as the secret `RELEASE_SIGNING_KEY` of an environment named `release`.
Keep a backup of that key: launchers refuse releases signed with any other.

When a patch no longer applies, the workflow stops before building. Update it against the new source:

```sh
tar xzf horizon-source.tar.gz && cd horizon-*
git init -q && git add -A && git commit -qm base
git apply --reject ../patches/0001-amethyst.patch   # the patch that failed: fix what was rejected
git diff > ../patches/0001-amethyst.patch
git commit -qam next                                # then the same for the ones after it
```

Only Windows x64 is built. The launcher uses Horizon's own builds on other systems.
