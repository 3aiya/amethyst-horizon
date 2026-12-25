"""Release checksums and signatures, Horizon's and ours (openssl does the Ed25519).

  release_files.py verify-upstream DIR TAG FILE...   Horizon's SHA256SUMS signature, then FILEs
  release_files.py sign DIR TAG KEY.pem FILE...      writes DIR/SHA256SUMS and DIR/SHA256SUMS.sig

A signature covers `horizon release <tag>\\n` followed by SHA256SUMS, for both.
"""
import base64
import hashlib
import pathlib
import subprocess
import sys
import tempfile

# Horizon's release keys (its crates/horizon-release-sign/release-keys.txt).
UPSTREAM_KEYS = [
    "MU4oiIQcCxkZvbwSjjXs7SySCuM6ywRQ3nGaJYZG0gw=",
    "m++JJAsVOqwwVfOArWR4yvwctB7mxJbeapvFs2ZcUfw=",
]
# The DER header of an Ed25519 public key; the raw 32 bytes follow it.
SPKI = bytes.fromhex("302a300506032b6570032100")


def message(tag, sums):
    return f"horizon release {tag}\n".encode() + sums


def sha256(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def verify_signature(tag, sums, signature_text, keys):
    with tempfile.TemporaryDirectory() as tmp:
        tmp = pathlib.Path(tmp)
        (tmp / "message").write_bytes(message(tag, sums))
        for line in signature_text.split():
            signature = base64.b64decode(line)
            if len(signature) != 64:
                continue
            (tmp / "sig").write_bytes(signature)
            for key in keys:
                (tmp / "key.der").write_bytes(SPKI + base64.b64decode(key))
                done = subprocess.run(
                    ["openssl", "pkeyutl", "-verify", "-pubin", "-inkey", tmp / "key.der", "-keyform", "DER",
                     "-rawin", "-in", tmp / "message", "-sigfile", tmp / "sig"],
                    capture_output=True)
                if done.returncode == 0:
                    return True
    return False


def verify_upstream(folder, tag, names):
    sums = (folder / "SHA256SUMS").read_bytes()
    if not verify_signature(tag, sums, (folder / "SHA256SUMS.sig").read_text(), UPSTREAM_KEYS):
        sys.exit("Horizon's SHA256SUMS is not signed with one of its release keys")
    listed = {}
    for line in sums.decode().splitlines():
        digest, name = line.split(maxsplit=1)
        listed[name.lstrip("*")] = digest.lower()
    for name in names:
        if listed.get(name) != sha256(folder / name):
            sys.exit(f"{name} does not match Horizon's signed SHA256SUMS")
        print(f"{name}: signed by Horizon")


def sign(folder, tag, key, names):
    sums = "".join(f"{sha256(folder / name)}  {name}\n" for name in names).encode()
    (folder / "SHA256SUMS").write_bytes(sums)
    with tempfile.TemporaryDirectory() as tmp:
        tmp = pathlib.Path(tmp)
        (tmp / "message").write_bytes(message(tag, sums))
        subprocess.run(["openssl", "pkeyutl", "-sign", "-inkey", key, "-rawin", "-in", tmp / "message",
                        "-out", tmp / "sig"], check=True)
        signature = (tmp / "sig").read_bytes()
    der = subprocess.run(["openssl", "pkey", "-in", key, "-pubout", "-outform", "DER"],
                         check=True, capture_output=True).stdout
    public = base64.b64encode(der[-32:]).decode()
    expected = (pathlib.Path(__file__).parent.parent / "release-key.pub").read_text().strip()
    if public != expected:
        sys.exit("the signing key is not the one release-key.pub names, so launchers would refuse this release")
    text = base64.b64encode(signature).decode() + "\n"
    if not verify_signature(tag, sums, text, [public]):
        sys.exit("the new signature does not verify")
    (folder / "SHA256SUMS.sig").write_bytes(text.encode())
    print(f"signed {len(names)} files for {tag}")


if __name__ == "__main__":
    task, folder, tag, *rest = sys.argv[1:]
    if task == "verify-upstream":
        verify_upstream(pathlib.Path(folder), tag, rest)
    elif task == "sign":
        sign(pathlib.Path(folder), tag, rest[0], rest[1:])
    else:
        sys.exit(__doc__)
