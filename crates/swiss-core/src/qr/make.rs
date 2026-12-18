//! Making a code from text and drawing it as pixels or SVG.

use std::fmt;

use qrcode::{Color, EcLevel, QrCode};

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
pub(super) fn placement(code: &Code, size: usize, margin: Margin) -> (usize, usize) {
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
