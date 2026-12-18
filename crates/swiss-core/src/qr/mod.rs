//! QR codes: making them from text (`qrcode`), drawing them as pixels or SVG, and reading them
//! from greyscale images (`rqrr`).
//!
//! - `make`: the module matrix, PNG pixels, SVG text and capacity errors.
//! - `read`: decoding from a greyscale buffer, and image checks.

mod make;
mod read;

pub use make::{Code, Level, MakeError, Margin, make, raster, svg};
pub use read::{
    ImageError, ImageKind, READ_MAX_BYTES, READ_MAX_PIXELS, READ_MAX_SIDE, check_image,
    grey_from_rgba, image_kind, image_size, read,
};

#[cfg(test)]
mod tests;
