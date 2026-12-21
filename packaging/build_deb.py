#!/usr/bin/env python3
"""Build the RustWA .deb package (amd64) without dpkg-deb.

Works on Windows and Linux: creates standard ar + tar.gz archives with
correct Unix ownership (root/root) and permissions (0755 for the binary).
"""

import argparse
import gzip
import hashlib
import io
import os
import stat
import sys
import tarfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MTIME = int(os.environ.get("SOURCE_DATE_EPOCH", "1765920000"))  # fixed, reproducible

DESKTOP = """[Desktop Entry]
Name=RustWA
Comment=Native WhatsApp desktop client
Exec=rustwa %U
Icon=rustwa
Terminal=false
Type=Application
Categories=Network;InstantMessaging;
StartupWMClass=rustwa
"""

ICON_SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
    '<rect width="64" height="64" rx="16" fill="#1FA855"/>'
    '<path d="M32 14c-10 0-18 7.6-18 17 0 4.4 1.8 8.4 4.8 11.4L16 50l8.4-2.4'
    'c2.3.9 4.9 1.4 7.6 1.4 10 0 18-7.6 18-17S42 14 32 14zm-8 15h16v3H24zm0 7h11v3H24z"'
    ' fill="#fff"/></svg>\n'
)

POSTINST = """#!/bin/sh
set -e
if [ "$1" = "configure" ]; then
    chmod 0755 /usr/bin/rustwa || true
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q /usr/share/applications || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
    fi
fi
exit 0
"""

POSTRM = """#!/bin/sh
set -e
if [ "$1" = "remove" ] || [ "$1" = "purge" ]; then
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q /usr/share/applications || true
    fi
fi
exit 0
"""


def read_cargo_version():
    with open(os.path.join(ROOT, "Cargo.toml"), "r", encoding="utf-8") as f:
        section = ""
        for line in f:
            s = line.strip()
            if s.startswith("["):
                section = s
            elif section == "[package]" and s.startswith("version"):
                return s.split("=", 1)[1].strip().strip('"')
    raise SystemExit("version not found in Cargo.toml")


def tar_gz(entries):
    """entries: list of (name, data or None for dir, mode)."""
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.USTAR_FORMAT) as tar:
        for name, data, mode in entries:
            info = tarfile.TarInfo(name)
            info.uid = 0
            info.gid = 0
            info.uname = "root"
            info.gname = "root"
            info.mtime = MTIME
            info.mode = mode
            if data is None:
                info.type = tarfile.DIRTYPE
                info.size = 0
                tar.addfile(info)
            else:
                info.type = tarfile.REGTYPE
                info.size = len(data)
                tar.addfile(info, io.BytesIO(data))
    return gzip.compress(raw.getvalue(), compresslevel=9, mtime=0)


def ar_archive(members):
    """members: list of (name, bytes). Writes a standard GNU/BSD ar file."""
    out = bytearray(b"!<arch>\n")
    for name, data in members:
        if len(name) > 16:
            raise SystemExit("ar member name too long: " + name)
        header = (
            name.ljust(16)
            + str(MTIME).ljust(12)
            + "0".ljust(6)
            + "0".ljust(6)
            + "100644".ljust(8)
            + str(len(data)).ljust(10)
            + "`\n"
        )
        if len(header) != 60:
            raise SystemExit("bad ar header length")
        out += header.encode("ascii")
        out += data
        if len(data) % 2:
            out += b"\n"
    return bytes(out)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary",
        default=os.path.join(ROOT, "target", "release", "rustwa"),
        help="path to the Linux x86_64 release binary",
    )
    parser.add_argument("--version", default=None)
    args = parser.parse_args()

    binary_path = os.path.abspath(args.binary)
    if not os.path.isfile(binary_path):
        raise SystemExit("Linux binary not found: " + binary_path)
    with open(binary_path, "rb") as f:
        binary = f.read()
    if binary[:4] != b"\x7fELF" or binary[4] != 2 or binary[18:20] != b"\x3e\x00":
        raise SystemExit("not an x86_64 ELF binary: " + binary_path)

    version = args.version or read_cargo_version()
    dist_dir = os.path.join(ROOT, "dist")
    os.makedirs(dist_dir, exist_ok=True)
    deb_path = os.path.join(dist_dir, "rustwa_%s_amd64.deb" % version)

    installed_kb = (len(binary) + 1023) // 1024 + 64
    control = (
        "Package: rustwa\n"
        "Version: %s\n"
        "Section: net\n"
        "Priority: optional\n"
        "Architecture: amd64\n"
        "Installed-Size: %d\n"
        "Depends: libc6 (>= 2.30), libasound2 | libasound2t64, libgl1, libegl1, "
        "libxkbcommon0, libxkbcommon-x11-0, libfontconfig1, libx11-6, libxcursor1, "
        "libxrandr2, libxi6, libwayland-client0, libwayland-egl1, libgcc-s1\n"
        "Recommends: xdg-desktop-portal, xdg-utils, libgl1-mesa-dri\n"
        "Maintainer: RustWA <marcofasi164-ops@users.noreply.github.com>\n"
        "Description: Fast native WhatsApp desktop client\n"
        " RustWA is a lightweight native desktop client for WhatsApp written in\n"
        " Rust. It uses a native window (no Electron, no browser) and stores chats,\n"
        " messages and the WhatsApp session locally in SQLite.\n"
    ) % (version, installed_kb)

    files = [
        ("usr/bin/rustwa", binary, 0o755),
        ("usr/share/applications/rustwa.desktop", DESKTOP.encode("utf-8"), 0o644),
        (
            "usr/share/icons/hicolor/scalable/apps/rustwa.svg",
            ICON_SVG.encode("utf-8"),
            0o644,
        ),
    ]
    dirs = [
        "usr",
        "usr/bin",
        "usr/share",
        "usr/share/applications",
        "usr/share/icons",
        "usr/share/icons/hicolor",
        "usr/share/icons/hicolor/scalable",
        "usr/share/icons/hicolor/scalable/apps",
    ]

    md5sums = "".join(
        "%s  %s\n" % (hashlib.md5(data).hexdigest(), rel)
        for rel, data, _mode in files
    )

    control_entries = [
        ("./control", control.encode("utf-8"), 0o644),
        ("./md5sums", md5sums.encode("utf-8"), 0o644),
        ("./postinst", POSTINST.encode("utf-8"), 0o755),
        ("./postrm", POSTRM.encode("utf-8"), 0o755),
    ]
    data_entries = [("./" + d, None, 0o755) for d in dirs]
    data_entries += [("./" + rel, data, mode) for rel, data, mode in files]

    deb = ar_archive(
        [
            ("debian-binary", b"2.0\n"),
            ("control.tar.gz", tar_gz(control_entries)),
            ("data.tar.gz", tar_gz(data_entries)),
        ]
    )
    tmp_path = deb_path + ".part"
    with open(tmp_path, "wb") as f:
        f.write(deb)
    os.replace(tmp_path, deb_path)
    print(
        "Built %s (%d bytes, binary mode 0755, version %s)"
        % (deb_path, len(deb), version)
    )


if __name__ == "__main__":
    sys.exit(main())
