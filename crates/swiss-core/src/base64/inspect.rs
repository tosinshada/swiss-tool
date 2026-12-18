//! What decoded bytes are, and what to call them when saved.

use std::fmt::Write;

/// An image format recognised from its signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Gif,
    Webp,
}

impl ImageFormat {
    pub fn name(self) -> &'static str {
        match self {
            ImageFormat::Png => "PNG",
            ImageFormat::Jpeg => "JPEG",
            ImageFormat::Gif => "GIF",
            ImageFormat::Webp => "WebP",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Gif => "gif",
            ImageFormat::Webp => "webp",
        }
    }

    fn sniff(bytes: &[u8]) -> Option<ImageFormat> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(ImageFormat::Png)
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(ImageFormat::Jpeg)
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            Some(ImageFormat::Gif)
        } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Some(ImageFormat::Webp)
        } else {
            None
        }
    }
}

/// What a run of bytes holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    /// UTF-8 text with no control characters but tab, carriage return and line feed. `json` is
    /// set when it is a JSON object or array.
    Text {
        json: bool,
    },
    /// Starts with the signature of an image format. Whether it decodes is checked separately.
    Image(ImageFormat),
    Binary,
}

impl Content {
    /// The file extension a saved copy should have, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Content::Text { json: true } => "json",
            Content::Text { json: false } => "txt",
            Content::Image(format) => format.extension(),
            Content::Binary => "bin",
        }
    }
}

/// Works out what `bytes` hold. Image signatures win over text, which can never start with one.
pub fn inspect(bytes: &[u8]) -> Content {
    if let Some(format) = ImageFormat::sniff(bytes) {
        return Content::Image(format);
    }
    match std::str::from_utf8(bytes) {
        Ok(text)
            if !text
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n')) =>
        {
            Content::Text {
                json: looks_like_json(text),
            }
        }
        _ => Content::Binary,
    }
}

fn looks_like_json(text: &str) -> bool {
    let trimmed = text.trim();
    (trimmed.starts_with('{') || trimmed.starts_with('[')) && rune_json::parse(trimmed).is_ok()
}

/// A hexadecimal view of the first `limit` bytes: offset, 16 bytes in hex, and their ASCII.
pub fn hex_dump(bytes: &[u8], limit: usize) -> String {
    let shown = &bytes[..bytes.len().min(limit)];
    let mut out = String::with_capacity(shown.len().div_ceil(16) * 78);
    for (row, chunk) in shown.chunks(16).enumerate() {
        write!(out, "{:08x}  ", row * 16).ok();
        for i in 0..16 {
            match chunk.get(i) {
                Some(b) => write!(out, "{b:02x} ").ok(),
                None => out.write_str("   ").ok(),
            };
            if i == 7 {
                out.push(' ');
            }
        }
        out.push_str(" |");
        out.extend(chunk.iter().map(|&b| {
            if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            }
        }));
        out.push_str("|\n");
    }
    out.pop();
    out
}

/// Suffixes that mark a file as holding Base64 text, stripped when naming the decoded file.
const BASE64_SUFFIXES: [&str; 4] = [".txt", ".b64", ".base64", ".b64.txt"];

/// The file name to suggest when saving output.
///
/// When encoding, the output is Base64 text: `photo.png` becomes `photo.png.b64.txt`. When
/// decoding, the name drops any Base64 suffix from the input file's name and ends in the
/// extension of what was decoded: `photo.png.b64` becomes `photo.png`, and `data.txt` holding a
/// PNG becomes `data.png`. Without an input file, the name is `encoded` or `decoded`.
pub fn suggested_name(encoding: bool, content: Content, input_name: Option<&str>) -> String {
    if encoding {
        return match input_name {
            Some(name) => format!("{name}.b64.txt"),
            None => "encoded.txt".to_owned(),
        };
    }
    let extension = content.extension();
    let Some(name) = input_name else {
        return format!("decoded.{extension}");
    };
    let mut stem = name;
    while let Some(shorter) = BASE64_SUFFIXES.iter().find_map(|suffix| {
        stem.len()
            .checked_sub(suffix.len())
            .filter(|&at| {
                at > 0 && stem.is_char_boundary(at) && stem[at..].eq_ignore_ascii_case(suffix)
            })
            .map(|at| &stem[..at])
    }) {
        stem = shorter;
    }
    let has_extension = stem
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case(extension));
    if has_extension {
        stem.to_owned()
    } else {
        format!("{stem}.{extension}")
    }
}
