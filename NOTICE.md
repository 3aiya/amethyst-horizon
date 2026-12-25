# Amethyst Horizon

Amethyst Horizon is a modified version of [Horizon](https://github.com/horizon-rust/horizon),
Minecraft: Java Edition rewritten in Rust. Horizon was founded by Ludovic Marie and is built by the
Horizon Team and [its contributors](https://github.com/horizon-rust/horizon/graphs/contributors).
The game is their work, and its copyright stays theirs. This is not an official Horizon build, and
the Horizon Team doesn't support it: report problems to
[3aiya/amethyst-horizon](https://github.com/3aiya/amethyst-horizon/issues).

What Amethyst changes:

- the name and icon on the game's windows, start screen and title screen, and an A for the H on the
  loading screen
- Amethyst Voice Chat (MIT, by 3aiya) is built into the game
- Amethyst Client (by 3aiya) is built into the game: HUD modules, macros, a styled scoreboard, chat
  tweaks and automatic login on the Amethyst Community's servers
- a server's resource packs can stay loaded after leaving it, so rejoining needs no reload
- Horizon's anonymous "I'm playing" ping is taken out, so this build isn't counted as Horizon's own
- the links for reporting problems and for the launcher lead to Amethyst

Horizon is licensed under the GNU LGPL, version 3 or later (`LICENSE`, with the GPL it builds on in
`LICENSES/`); code from before its change of licence is also under the MIT licence
(`LICENSES/MIT.txt`). Amethyst's changes to it are under the same LGPL. The complete source of each
build is attached to its release as `amethyst-horizon-source.tar.gz`; third-party notices are in
that source's `THIRD_PARTY_NOTICES.md`.

NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.
