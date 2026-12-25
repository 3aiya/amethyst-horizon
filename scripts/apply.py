"""Turns an unpacked Horizon source tree into Amethyst Horizon's.

  apply.py SOURCE VOICE

SOURCE is Horizon's `horizon-source.tar.gz`, unpacked; VOICE a checkout of
amethyst-voice-chat. Applies patches/, the icons, Amethyst Client
(crates/) and the built-in voice chat.
Anything upstream moved makes this fail rather than build something half done.
"""
import json
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.encode())


def replace_once(text, old, new, what):
    if text.count(old) != 1:
        sys.exit(f"{what}: expected `{old}` once, found it {text.count(old)} times")
    return text.replace(old, new)


def patches(source):
    for patch in sorted((ROOT / "patches").glob("*.patch")):
        # A source tree in no repository of its own: keep git from finding one above it.
        done = subprocess.run(["git", "-c", "core.autocrlf=false", "apply", "--verbose", str(patch)], cwd=source,
                              env={**__import__("os").environ, "GIT_CEILING_DIRECTORIES": str(source.parent)})
        if done.returncode:
            sys.exit(f"{patch.name} no longer applies to this Horizon; update it by hand")


def icons(source):
    for name, dest in [("horizon.ico", "packaging/icons/horizon.ico"),
                       ("horizon-64.png", "crates/horizon-theme/icons/horizon-64.png")]:
        if not (source / dest).is_file():
            sys.exit(f"Horizon has no {dest} any more")
        shutil.copyfile(ROOT / "icons" / name, source / dest)
    shutil.copyfile(ROOT / "icons" / "watermark.png",
                    source / "crates/horizon-client/assets/horizon/textures/gui/amethyst_watermark.png")


def crates(source):
    """Amethyst Client and what it shares with the engine, as crates of the game."""
    for name in ("bridge", "client"):
        shutil.copytree(ROOT / "crates" / name, source / "amethyst" / name)


def voice_chat(source, voice):
    """The voice chat mod as a crate of the game, the way Horizon builds in its own
    `horizon_inventory` (extras/mods/inventory)."""
    crate = source / "amethyst" / "voice"
    if crate.exists():
        sys.exit(f"{crate} is there already")
    shutil.copytree(voice / "src", crate / "src")
    shutil.copyfile(voice / "LICENSE", crate / "LICENSE")

    cargo = (voice / "Cargo.toml").read_text(encoding="utf-8")
    cargo = re.sub(r'^name = "[^"]*"$', 'name = "amethyst-voice"', cargo, count=1, flags=re.M)
    cargo = replace_once(cargo, ".horizon/sdk/api/crates/horizon-mod-api", "../../crates/horizon-mod-api", "voice Cargo.toml")
    write(crate / "Cargo.toml", cargo)

    # A built-in mod has no [native] table, and is off until the player's mod list says otherwise.
    manifest = (voice / "horizon-mod.toml").read_text(encoding="utf-8")
    manifest = re.split(r"^(?:#[^\n]*\n)*\[native\]", manifest, maxsplit=1, flags=re.M)[0].rstrip()
    write(crate / "horizon-mod.toml", manifest + "\nbuiltin = true\ndefault_enabled = false\n")

    lib = (crate / "src" / "lib.rs").read_text(encoding="utf-8")
    lib += '''
/// The manifest the game reads, as this mod has no package on disk.
pub const MANIFEST_TOML: &str = include_str!("../horizon-mod.toml");

pub const BUILT: mod_api::__private::native::BuiltMod = mod_api::__private::native::BuiltMod {
    id: MOD_ID,
    version: env!("CARGO_PKG_VERSION"),
    side: mod_api::Side::Client,
};

pub fn entry() -> mod_api::ModEntry {
    mod_api::ModEntry::new(MOD_ID, Box::new(VoiceMod))
}
'''
    write(crate / "src" / "lib.rs", lib)


def language(source, voice):
    """A built-in mod brings no assets, so its strings go in the game's own file."""
    path = source / "crates/horizon-client/assets/horizon/lang/en_us.json"
    strings = json.loads(path.read_text(encoding="utf-8"))
    ours = json.loads((voice / "assets/amethyst_voice/lang/en_us.json").read_text(encoding="utf-8"))
    about = "horizon.mods.screen.horizon.description"
    if about not in strings:
        sys.exit(f"Horizon has no {about} any more")
    strings[about] = ("Amethyst Horizon: a modified build of Horizon, by the Horizon Team and its contributors "
                      "(LGPL-3.0-or-later). " + strings[about])
    strings.update(ours)
    strings["amethyst_client.key.category"] = "Amethyst Client"
    strings["amethyst_client.key.menu"] = "Open the menu"
    write(path, json.dumps(strings, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    source, voice = (pathlib.Path(a).resolve() for a in sys.argv[1:])
    patches(source)
    icons(source)
    crates(source)
    voice_chat(source, voice)
    language(source, voice)
    print("applied")
