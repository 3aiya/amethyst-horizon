"""Makes the release archive: Horizon's own, with our game in it.

  package.py OFFICIAL.zip GAME.exe OUT.zip COMMIT

Only `horizon-client.exe` is ours. The other programs, the wasm runtime and
the exporters (which need Minecraft's jars to compile) are the ones Horizon
built from the same commit.
"""
import datetime
import json
import pathlib
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
FOLDER = "horizon-windows-x64/"
GAME = FOLDER + "horizon-client.exe"


def main(official, game, out, commit):
    voice = json.loads((ROOT / "voice.json").read_text())
    today = datetime.date.today().isoformat()
    notice = (ROOT / "NOTICE.md").read_text(encoding="utf-8")
    notice += f"\nThis build: modified on {today} from Horizon commit {commit}.\n"
    with zipfile.ZipFile(official) as old, zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as new:
        names = old.namelist()
        for needed in (GAME, FOLDER + "horizon-prepare.exe", FOLDER + "exporters/manifest.json", FOLDER + "LICENSE"):
            if needed not in names:
                sys.exit(f"Horizon's archive has no {needed}")
        for entry in old.infolist():
            if entry.filename != GAME:
                new.writestr(entry, old.read(entry), zipfile.ZIP_DEFLATED)
        new.write(game, GAME)
        new.writestr(FOLDER + "NOTICE-AMETHYST.md", notice)
        # What the launcher reads to know this build needs no compiling for these mods.
        new.writestr(FOLDER + "amethyst.json", json.dumps(
            {"upstream": commit, "builtinMods": ["amethyst_voice"], "voice": voice["commit"]}, indent=2) + "\n")
    print(f"{out}: {pathlib.Path(out).stat().st_size} bytes")


if __name__ == "__main__":
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    main(*sys.argv[1:])
