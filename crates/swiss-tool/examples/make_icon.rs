//! Makes `assets/logo/swiss-tool.ico` from the logo SVG. Run through `scripts/make-icon.ps1`.
//!
//! ```text
//! make_icon <logo.svg> <small.svg> <out.ico> <preview-dir>
//! ```
//!
//! Sizes up to `SMALL_UP_TO` pixels are drawn from `small.svg`, a version of the logo with thicker
//! strokes that stays legible at 16 pixels; the rest from `logo.svg`. Every size is stored as a
//! 32-bit bitmap with straight alpha, and also written to `preview-dir` as a PNG to look at.

use std::path::Path;

/// The sizes Windows asks for: Explorer's views, the title bar and taskbar at each display scale.
const SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

/// The largest size drawn from the small-size SVG.
const SMALL_UP_TO: u32 = 24;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [logo, small, out, preview] = args.as_slice() else {
        eprintln!("usage: make_icon <logo.svg> <small.svg> <out.ico> <preview-dir>");
        std::process::exit(2);
    };
    let logo = read(logo);
    let small = read(small);
    std::fs::create_dir_all(preview).expect("create the preview folder");

    let mut images = Vec::new();
    for size in SIZES {
        let svg = if size <= SMALL_UP_TO { &small } else { &logo };
        let rgba = render(svg, size);
        let png = rune::encode_png_rgba8(size, size, &rgba).expect("encode a preview PNG");
        let name = Path::new(preview).join(format!("icon-{size}.png"));
        std::fs::write(&name, png).expect("write a preview PNG");
        images.push((size, rgba));
    }
    std::fs::write(out, ico(&images)).expect("write the .ico");
    println!("Wrote {out} with sizes {SIZES:?}, previews in {preview}");
}

fn read(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

/// The SVG drawn into a `size` × `size` straight-alpha RGBA buffer.
fn render(svg: &[u8], size: u32) -> Vec<u8> {
    let (w, h, _, rgba) = rune_svg::render_svg_rgba(svg, size, &rune_svg::SvgOptions::default())
        .expect("render the logo SVG");
    assert_eq!((w, h), (size, size), "the logo SVG must be square");
    rgba
}

/// An `.ico` file holding each image as a 32-bit bitmap.
fn ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let bitmaps: Vec<Vec<u8>> = images
        .iter()
        .map(|(size, rgba)| bitmap(*size, rgba))
        .collect();
    let count = u16::try_from(images.len()).expect("few images");
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    out.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6 + 16 * u32::from(count);
    for ((size, _), data) in images.iter().zip(&bitmaps) {
        // A width or height of 256 is written as 0.
        let side = u8::try_from(*size % 256).expect("sizes up to 256");
        out.extend_from_slice(&[side, side, 0, 0]); // width, height, colours, reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        let len = u32::try_from(data.len()).expect("small bitmap");
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += len;
    }
    for data in bitmaps {
        out.extend_from_slice(&data);
    }
    out
}

/// One icon image: a BITMAPINFOHEADER, BGRA rows from the bottom up, then an all-clear AND mask
/// (the alpha channel decides transparency).
fn bitmap(size: u32, rgba: &[u8]) -> Vec<u8> {
    let side = usize::try_from(size).expect("small size");
    let mask_row = side.div_ceil(32) * 4;
    let pixels = side * side * 4;
    let mask = mask_row * side;
    let mut out = Vec::with_capacity(40 + pixels + mask);
    let width = i32::try_from(size).expect("small size");
    out.extend_from_slice(&40u32.to_le_bytes()); // header size
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&(width * 2).to_le_bytes()); // image and mask, stacked
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
    out.extend_from_slice(&0u32.to_le_bytes()); // no compression
    out.extend_from_slice(&u32::try_from(pixels + mask).expect("small").to_le_bytes());
    out.extend_from_slice(&[0; 16]); // resolution and palette: unused
    for row in rgba.chunks_exact(side * 4).rev() {
        for &[r, g, b, a] in row.as_chunks::<4>().0 {
            out.extend_from_slice(&[b, g, r, a]);
        }
    }
    out.resize(out.len() + mask, 0);
    out
}
