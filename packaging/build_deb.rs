//! Build the RustWA .deb package (amd64) with only Rust and the system gzip.
//!
//! Usage: rustc -O --edition 2021 packaging/build_deb.rs -o target/build_deb
//!        target/build_deb --binary target/release/rustwa
//!
//! Writes a standard ar archive with control.tar.gz and data.tar.gz,
//! ownership root/root and mode 0755 for the binary.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MTIME: u64 = 1_765_920_000; // fixed timestamp for reproducible packages

const DESKTOP: &str = "[Desktop Entry]
Name=RustWA
Comment=Native WhatsApp desktop client
Exec=rustwa %U
Icon=rustwa
Terminal=false
Type=Application
Categories=Network;InstantMessaging;
StartupWMClass=rustwa
";

const ICON_SVG: &str = concat!(
    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\">",
    "<rect width=\"64\" height=\"64\" rx=\"16\" fill=\"#1FA855\"/>",
    "<path d=\"M32 14c-10 0-18 7.6-18 17 0 4.4 1.8 8.4 4.8 11.4L16 50l8.4-2.4",
    "c2.3.9 4.9 1.4 7.6 1.4 10 0 18-7.6 18-17S42 14 32 14zm-8 15h16v3H24zm0 7h11v3H24z\"",
    " fill=\"#fff\"/></svg>\n"
);

const POSTINST: &str = "#!/bin/sh
set -e
if [ \"$1\" = \"configure\" ]; then
    chmod 0755 /usr/bin/rustwa || true
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q /usr/share/applications || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
    fi
fi
exit 0
";

const POSTRM: &str = "#!/bin/sh
set -e
if [ \"$1\" = \"remove\" ] || [ \"$1\" = \"purge\" ]; then
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q /usr/share/applications || true
    fi
fi
exit 0
";

struct Entry {
    name: String,
    data: Option<Vec<u8>>,
    mode: u32,
}

fn root_dir() -> PathBuf {
    // packaging/build_deb.rs -> project root
    let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    let mut candidates = vec![PathBuf::from(".")];
    if let Some(parent) = exe.parent() {
        candidates.push(parent.to_path_buf());
        if let Some(grand) = parent.parent() {
            candidates.push(grand.to_path_buf());
        }
    }
    for dir in candidates {
        if dir.join("Cargo.toml").is_file() {
            return dir;
        }
    }
    PathBuf::from(".")
}

fn read_cargo_version(root: &Path) -> Result<String, String> {
    let text = fs::read_to_string(root.join("Cargo.toml")).map_err(|e| e.to_string())?;
    let mut in_package = false;
    for line in text.lines() {
        let s = line.trim();
        if s.starts_with('[') {
            in_package = s == "[package]";
        } else if in_package && s.starts_with("version") {
            if let Some((_, value)) = s.split_once('=') {
                return Ok(value.trim().trim_matches('"').to_string());
            }
        }
    }
    Err("version not found in Cargo.toml".to_string())
}

/// Write a USTAR tar header block.
fn tar_header(name: &str, size: u64, mode: u32, is_dir: bool) -> [u8; 512] {
    let mut h = [0u8; 512];
    let put = |h: &mut [u8; 512], start: usize, bytes: &[u8]| {
        let len = bytes.len().min(512 - start);
        h[start..start + len].copy_from_slice(&bytes[..len]);
    };
    put(&mut h, 0, name.as_bytes());
    put(&mut h, 100, format!("{:07o}\0", mode).as_bytes());
    put(&mut h, 108, b"0000000\0");
    put(&mut h, 116, b"0000000\0");
    put(&mut h, 124, format!("{:011o}\0", size).as_bytes());
    put(&mut h, 136, format!("{:011o}\0", MTIME).as_bytes());
    put(&mut h, 148, b"        ");
    h[156] = if is_dir { b'5' } else { b'0' };
    put(&mut h, 257, b"ustar\0");
    put(&mut h, 263, b"00");
    put(&mut h, 265, b"root");
    put(&mut h, 297, b"root");
    put(&mut h, 329, b"0000000\0");
    put(&mut h, 337, b"0000000\0");
    let sum: u32 = h.iter().map(|b| *b as u32).sum();
    let checksum = format!("{:06o}\0 ", sum);
    h[148..156].copy_from_slice(checksum.as_bytes());
    h
}

fn tar_archive(entries: &[Entry]) -> Vec<u8> {
    let mut out = Vec::new();
    for entry in entries {
        let is_dir = entry.data.is_none();
        let data = entry.data.as_deref().unwrap_or(&[]);
        let name = if is_dir {
            format!("{}/", entry.name.trim_end_matches('/'))
        } else {
            entry.name.clone()
        };
        let header = tar_header(&name, data.len() as u64, entry.mode, is_dir);
        out.extend_from_slice(&header);
        out.extend_from_slice(data);
        let rem = data.len() % 512;
        if rem != 0 {
            out.resize(out.len() + (512 - rem), 0);
        }
    }
    out.resize(out.len() + 1024, 0);
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        crc = table[((crc ^ *byte as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Valid gzip stream made of uncompressed ("stored") deflate blocks.
/// Used only when the system gzip tool is not available.
fn gzip_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1f, 0x8b, 0x08, 0, 0, 0, 0, 0, 0, 0xff];
    if data.is_empty() {
        out.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    } else {
        let mut offset = 0usize;
        while offset < data.len() {
            let len = (data.len() - offset).min(65535);
            let last = offset + len >= data.len();
            out.push(if last { 1 } else { 0 });
            out.extend_from_slice(&(len as u16).to_le_bytes());
            out.extend_from_slice(&(!(len as u16)).to_le_bytes());
            out.extend_from_slice(&data[offset..offset + len]);
            offset += len;
        }
    }
    out.extend_from_slice(&crc32(data).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out
}

fn gzip_compress(data: &[u8], scratch: &Path, tag: &str) -> Vec<u8> {
    let raw = scratch.join(format!("rustwa-{tag}.tar"));
    let gz = scratch.join(format!("rustwa-{tag}.tar.gz"));
    let _ = fs::write(&raw, data);
    let _ = fs::remove_file(&gz);
    let ok = Command::new("gzip")
        .args(["-9", "-n", "-k", "-f"])
        .arg(&raw)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let result = if ok {
        fs::read(&gz).ok()
    } else {
        None
    };
    let _ = fs::remove_file(&raw);
    let _ = fs::remove_file(&gz);
    result.unwrap_or_else(|| gzip_stored(data))
}

fn ar_archive(members: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::from(&b"!<arch>\n"[..]);
    for (name, data) in members {
        assert!(name.len() <= 16, "ar member name too long: {name}");
        let header = format!(
            "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            name,
            MTIME,
            0,
            0,
            "100644",
            data.len()
        );
        assert_eq!(header.len(), 60);
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(data);
        if data.len() % 2 == 1 {
            out.push(b'\n');
        }
    }
    out
}

fn md5(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());
    let (mut a0, mut b0, mut c0, mut d0) =
        (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            *word = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let tmp = d;
            d = c;
            c = b;
            let x = a
                .wrapping_add(f)
                .wrapping_add(K[i])
                .wrapping_add(m[g]);
            b = b.wrapping_add(x.rotate_left(S[i]));
            a = tmp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = String::new();
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

fn main() {
    let mut args = env::args().skip(1);
    let mut binary_arg: Option<String> = None;
    let mut version_arg: Option<String> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--binary" => binary_arg = args.next(),
            "--version" => version_arg = args.next(),
            "--help" | "-h" => {
                println!(
                    "RustWA .deb builder\n\nUsage: build_deb [--binary <PATH>] [--version <VERSION>]"
                );
                return;
            }
            _ => {}
        }
    }

    let root = root_dir();
    let binary_path = binary_arg
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target").join("release").join("rustwa"));
    let binary = match fs::read(&binary_path) {
        Ok(bytes) => bytes,
        Err(_) => {
            eprintln!("Linux binary not found: {}", binary_path.display());
            std::process::exit(1);
        }
    };
    if binary.len() < 20
        || &binary[0..4] != b"\x7fELF"
        || binary[4] != 2
        || &binary[18..20] != b"\x3e\x00"
    {
        eprintln!("not an x86_64 ELF binary: {}", binary_path.display());
        std::process::exit(1);
    }

    let version = version_arg.or_else(|| read_cargo_version(&root).ok());
    let Some(version) = version else {
        eprintln!("version not found in Cargo.toml");
        std::process::exit(1);
    };

    let dist = root.join("dist");
    if let Err(err) = fs::create_dir_all(&dist) {
        eprintln!("Could not create dist folder: {err}");
        std::process::exit(1);
    }
    let deb_path = dist.join(format!("rustwa_{version}_amd64.deb"));

    let installed_kb = (binary.len() + 1023) / 1024 + 64;
    let control = format!(
        "Package: rustwa\n\
Version: {version}\n\
Section: net\n\
Priority: optional\n\
Architecture: amd64\n\
Installed-Size: {installed_kb}\n\
Depends: libc6 (>= 2.35), libstdc++6, libgcc-s1, libasound2 | libasound2t64, libgl1, libegl1, libxkbcommon0, libxkbcommon-x11-0, libfontconfig1, libx11-6, libxcursor1, libxrandr2, libxi6, libwayland-client0, libwayland-egl1\n\
Recommends: xdg-desktop-portal, xdg-utils, libgl1-mesa-dri\n\
Maintainer: RustWA <marcofasi164-ops@users.noreply.github.com>\n\
Description: Fast native WhatsApp desktop client\n \
RustWA is a lightweight native desktop client for WhatsApp written in\n \
Rust. It uses a native window (no Electron, no browser) and stores chats,\n \
messages and the WhatsApp session locally in SQLite.\n"
    );

    let desktop = DESKTOP.as_bytes().to_vec();
    let icon = ICON_SVG.as_bytes().to_vec();
    let files: Vec<(&str, &[u8], u32)> = vec![
        ("usr/bin/rustwa", binary.as_slice(), 0o755),
        ("usr/share/applications/rustwa.desktop", desktop.as_slice(), 0o644),
        (
            "usr/share/icons/hicolor/scalable/apps/rustwa.svg",
            icon.as_slice(),
            0o644,
        ),
    ];
    let dirs = [
        "usr",
        "usr/bin",
        "usr/share",
        "usr/share/applications",
        "usr/share/icons",
        "usr/share/icons/hicolor",
        "usr/share/icons/hicolor/scalable",
        "usr/share/icons/hicolor/scalable/apps",
    ];

    let mut md5sums = String::new();
    for (rel, data, _) in &files {
        md5sums.push_str(&format!("{}  {}\n", md5(data), rel));
    }

    let control_entries = vec![
        Entry { name: "./control".into(), data: Some(control.into_bytes()), mode: 0o644 },
        Entry { name: "./md5sums".into(), data: Some(md5sums.into_bytes()), mode: 0o644 },
        Entry { name: "./postinst".into(), data: Some(POSTINST.as_bytes().to_vec()), mode: 0o755 },
        Entry { name: "./postrm".into(), data: Some(POSTRM.as_bytes().to_vec()), mode: 0o755 },
    ];
    let mut data_entries: Vec<Entry> = dirs
        .iter()
        .map(|d| Entry { name: format!("./{d}"), data: None, mode: 0o755 })
        .collect();
    for (rel, data, mode) in &files {
        data_entries.push(Entry {
            name: format!("./{rel}"),
            data: Some(data.to_vec()),
            mode: *mode,
        });
    }

    let control_tar = tar_archive(&control_entries);
    let data_tar = tar_archive(&data_entries);
    let control_gz = gzip_compress(&control_tar, &dist, "control");
    let data_gz = gzip_compress(&data_tar, &dist, "data");

    let deb = ar_archive(&[
        ("debian-binary", b"2.0\n".to_vec()),
        ("control.tar.gz", control_gz),
        ("data.tar.gz", data_gz),
    ]);
    let tmp_path = deb_path.with_extension("deb.part");
    if let Err(err) = fs::write(&tmp_path, &deb) {
        eprintln!("Could not write package: {err}");
        std::process::exit(1);
    }
    if let Err(err) = fs::rename(&tmp_path, &deb_path) {
        eprintln!("Could not move package: {err}");
        std::process::exit(1);
    }
    println!(
        "Built {} ({} bytes, binary mode 0755, version {})",
        deb_path.display(),
        deb.len(),
        version
    );
}
