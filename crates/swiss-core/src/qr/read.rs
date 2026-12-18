//! Reading codes from greyscale images, and checking image files before they are decoded.

use std::fmt;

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
