//! QR codes: making them from text (`qrcode`), drawing them as pixels or SVG, and reading them
//! from greyscale images (`rqrr`).

use std::fmt;

use qrcode::{Color, EcLevel, QrCode};

#[cfg(test)]
mod tests;

/// Error correction, from least to most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    Low,
    #[default]
    Medium,
    Quartile,
    High,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::Low, Level::Medium, Level::Quartile, Level::High];

    pub fn label(self) -> &'static str {
        match self {
            Level::Low => "Low",
            Level::Medium => "Medium",
            Level::Quartile => "Quartile",
            Level::High => "High",
        }
    }

    /// The line under the choice.
    pub fn explanation(self) -> &'static str {
        match self {
            Level::Low => "Low survives about 7% damage. It fits the most content.",
            Level::Medium => "Medium survives about 15% damage. Use High for printed codes.",
            Level::Quartile => "Quartile survives about 25% damage. Use High for printed codes.",
            Level::High => "High survives about 30% damage, the most for printed codes.",
        }
    }

    /// The most bytes a version 40 code holds at this level in byte mode.
    pub fn limit(self) -> usize {
        match self {
            Level::Low => 2953,
            Level::Medium => 2331,
            Level::Quartile => 1663,
            Level::High => 1273,
        }
    }

    fn ec(self) -> EcLevel {
        match self {
            Level::Low => EcLevel::L,
            Level::Medium => EcLevel::M,
            Level::Quartile => EcLevel::Q,
            Level::High => EcLevel::H,
        }
    }
}

/// The light border around a code, in modules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Margin {
    #[default]
    Four,
    Two,
    None,
}

impl Margin {
    pub const ALL: [Margin; 3] = [Margin::Four, Margin::Two, Margin::None];

    pub fn modules(self) -> usize {
        match self {
            Margin::Four => 4,
            Margin::Two => 2,
            Margin::None => 0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Margin::Four => "4 modules",
            Margin::Two => "2 modules",
            Margin::None => "None",
        }
    }
}

/// A made code: its modules, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    width: usize,
    dark: Vec<bool>,
}

impl Code {
    /// Modules along each side.
    pub fn width(&self) -> usize {
        self.width
    }

    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.width + x]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MakeError {
    /// Too long at the chosen level; `fits` is the highest lower level that holds it.
    TooLong { level: Level, fits: Option<Level> },
    /// Too long even at Low.
    TooLongForAny,
}

fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl fmt::Display for MakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MakeError::TooLong { level, fits } => {
                write!(
                    f,
                    "This is too long for {} error correction, which holds up to {} characters.",
                    level.label(),
                    thousands(level.limit())
                )?;
                if let Some(fits) = fits {
                    write!(f, " {} error correction fits it.", fits.label())?;
                }
                Ok(())
            }
            MakeError::TooLongForAny => write!(
                f,
                "This is too long for a QR code, which holds up to {} characters.",
                thousands(Level::Low.limit())
            ),
        }
    }
}

fn encode(text: &str, level: Level) -> Option<Code> {
    let code = QrCode::with_error_correction_level(text.as_bytes(), level.ec()).ok()?;
    let dark: Vec<bool> = code
        .to_colors()
        .into_iter()
        .map(|c| c == Color::Dark)
        .collect();
    let width = (dark.len() as f64).sqrt() as usize;
    Some(Code { width, dark })
}

/// Makes the smallest code that holds `text` as UTF-8 at `level`.
pub fn make(text: &str, level: Level) -> Result<Code, MakeError> {
    if let Some(code) = encode(text, level) {
        return Ok(code);
    }
    let fits = Level::ALL
        .into_iter()
        .filter(|l| *l < level)
        .rev()
        .find(|l| encode(text, *l).is_some());
    match fits {
        Some(fits) => Err(MakeError::TooLong {
            level,
            fits: Some(fits),
        }),
        None if level == Level::Low => Err(MakeError::TooLongForAny),
        None if encode(text, Level::Low).is_none() => Err(MakeError::TooLongForAny),
        None => Err(MakeError::TooLong { level, fits: None }),
    }
}

/// Where the modules sit in a `size`-pixel image: module size and the light border before
/// the first module.
fn placement(code: &Code, size: usize, margin: Margin) -> (usize, usize) {
    let span = code.width + 2 * margin.modules();
    let scale = (size / span).max(1);
    let leftover = size.saturating_sub(scale * code.width);
    (scale, leftover / 2)
}

/// The code as a `size` × `size` greyscale image (0 dark, 255 light). Every module is the same
/// whole number of pixels; the pixels left over are added to the light border, split equally.
pub fn raster(code: &Code, size: usize, margin: Margin) -> Vec<u8> {
    let (scale, offset) = placement(code, size, margin);
    let mut pixels = vec![255u8; size * size];
    for y in 0..code.width {
        for x in 0..code.width {
            if !code.is_dark(x, y) {
                continue;
            }
            for py in offset + y * scale..offset + (y + 1) * scale {
                let row = py * size;
                pixels[row + offset + x * scale..row + offset + (x + 1) * scale].fill(0);
            }
        }
    }
    pixels
}

/// The code as an SVG whose width and height are `size`, drawn in modules with one path.
pub fn svg(code: &Code, size: usize, margin: Margin) -> String {
    let m = margin.modules();
    let total = code.width + 2 * m;
    let mut path = String::new();
    for y in 0..code.width {
        let mut x = 0;
        while x < code.width {
            if code.is_dark(x, y) {
                let start = x;
                while x < code.width && code.is_dark(x, y) {
                    x += 1;
                }
                path.push_str(&format!(
                    "M{} {}h{}v1h-{}z",
                    start + m,
                    y + m,
                    x - start,
                    x - start
                ));
            } else {
                x += 1;
            }
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" \
         viewBox=\"0 0 {total} {total}\" shape-rendering=\"crispEdges\">\
         <rect width=\"{total}\" height=\"{total}\" fill=\"#ffffff\"/>\
         <path fill=\"#000000\" d=\"{path}\"/></svg>\n"
    )
}

/// Images are scaled down to this longest side before reading.
pub const READ_MAX_SIDE: usize = 2000;

/// Reads every QR code in a greyscale image (0 dark, 255 light), in the order found. Codes found
/// but not decoded are left out.
pub fn read(grey: &[u8], width: usize, height: usize) -> Vec<String> {
    if width == 0 || height == 0 || grey.len() < width * height {
        return Vec::new();
    }
    let factor = width.max(height).div_ceil(READ_MAX_SIDE).max(1);
    let (w, h) = (width.div_ceil(factor), height.div_ceil(factor));
    let mut image = if factor == 1 {
        rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| grey[y * width + x])
    } else {
        // Average each factor × factor block.
        rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| {
            let (x0, y0) = (x * factor, y * factor);
            let (x1, y1) = ((x0 + factor).min(width), (y0 + factor).min(height));
            let mut sum = 0u32;
            for yy in y0..y1 {
                for xx in x0..x1 {
                    sum += u32::from(grey[yy * width + xx]);
                }
            }
            (sum / ((x1 - x0) * (y1 - y0)) as u32) as u8
        })
    };
    let mut found = Vec::new();
    for grid in image.detect_grids() {
        if let Ok((_, text)) = grid.decode()
            && !found.contains(&text)
        {
            found.push(text);
        }
    }
    found
}

/// Greyscale from RGBA, with transparent pixels read as light.
pub fn grey_from_rgba(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let (r, g, b, a) = (
                u32::from(p[0]),
                u32::from(p[1]),
                u32::from(p[2]),
                u32::from(p[3]),
            );
            let luma = (299 * r + 587 * g + 114 * b) / 1000;
            ((luma * a + 255 * (255 - a)) / 255) as u8
        })
        .collect()
}

/// The image formats Read accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageKind {
    Png,
    Jpeg,
    Gif,
    WebP,
}

/// Read accepts files up to 50 MB.
pub const READ_MAX_BYTES: usize = 50 * 1024 * 1024;
/// And images up to 64 megapixels.
pub const READ_MAX_PIXELS: u64 = 64_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageError {
    NotAnImage,
    TooLarge,
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ImageError::NotAnImage => "Only PNG, JPEG, GIF and WebP images can be read.",
            ImageError::TooLarge => {
                "This image is too large to read. Images up to 50 MB and 64 megapixels can be read."
            }
        })
    }
}

/// Checks an image file before decoding: a supported format, within the byte and pixel limits.
pub fn check_image(bytes: &[u8]) -> Result<ImageKind, ImageError> {
    if bytes.len() > READ_MAX_BYTES {
        return Err(ImageError::TooLarge);
    }
    let kind = image_kind(bytes).ok_or(ImageError::NotAnImage)?;
    if let Some((w, h)) = image_size(kind, bytes)
        && u64::from(w) * u64::from(h) > READ_MAX_PIXELS
    {
        return Err(ImageError::TooLarge);
    }
    Ok(kind)
}

pub fn image_kind(bytes: &[u8]) -> Option<ImageKind> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(ImageKind::Png)
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some(ImageKind::Jpeg)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(ImageKind::Gif)
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(ImageKind::WebP)
    } else {
        None
    }
}

fn be16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes(
        b.get(at..at + 2)?.try_into().ok()?,
    )))
}

fn le16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_le_bytes(
        b.get(at..at + 2)?.try_into().ok()?,
    )))
}

fn le24(b: &[u8], at: usize) -> Option<u32> {
    let s = b.get(at..at + 3)?;
    Some(u32::from(s[0]) | u32::from(s[1]) << 8 | u32::from(s[2]) << 16)
}

/// The pixel size from the header, when it can be found.
pub fn image_size(kind: ImageKind, b: &[u8]) -> Option<(u32, u32)> {
    match kind {
        ImageKind::Png => Some((
            u32::from_be_bytes(b.get(16..20)?.try_into().ok()?),
            u32::from_be_bytes(b.get(20..24)?.try_into().ok()?),
        )),
        ImageKind::Gif => Some((le16(b, 6)?, le16(b, 8)?)),
        ImageKind::Jpeg => {
            let mut i = 2;
            while i + 9 < b.len() {
                if b[i] != 0xff {
                    i += 1;
                    continue;
                }
                let marker = b[i + 1];
                if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
                    return Some((be16(b, i + 7)?, be16(b, i + 5)?));
                }
                if marker == 0xd8 || marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
                    i += 2;
                } else {
                    i += 2 + be16(b, i + 2)? as usize;
                }
            }
            None
        }
        ImageKind::WebP => match b.get(12..16)? {
            b"VP8X" => Some((le24(b, 24)? + 1, le24(b, 27)? + 1)),
            b"VP8L" => {
                let bits = u32::from_le_bytes(b.get(21..25)?.try_into().ok()?);
                Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
            }
            b"VP8 " => Some((le16(b, 26)? & 0x3fff, le16(b, 28)? & 0x3fff)),
            _ => None,
        },
    }
}
