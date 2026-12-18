use super::make::placement;
use super::*;

const URL: &str = "https://status.example.com/incidents/2026-12-18";

fn read_back(code: &Code, size: usize, margin: Margin) -> Vec<String> {
    read(&raster(code, size, margin), size, size)
}

// 7.1 Making.

#[test]
fn every_level_and_size_reads_back() {
    for level in Level::ALL {
        let code = make(URL, level).unwrap();
        for size in [256, 512, 1024] {
            for margin in Margin::ALL {
                assert_eq!(
                    read_back(&code, size, margin),
                    [URL],
                    "{level:?} at {size} px, {margin:?}"
                );
            }
        }
    }
}

#[test]
fn utf8_content_reads_back() {
    let code = make("Café ☕", Level::Medium).unwrap();
    assert_eq!(read_back(&code, 512, Margin::Four), ["Café ☕"]);
}

#[test]
fn higher_correction_has_the_same_or_more_modules() {
    let low = make(URL, Level::Low).unwrap();
    let high = make(URL, Level::High).unwrap();
    assert!(high.width() >= low.width());
    assert_ne!(low, high);
}

#[test]
fn the_raster_is_exactly_the_size_with_whole_pixel_modules() {
    let code = make(URL, Level::Medium).unwrap();
    for size in [256, 512, 1024] {
        let pixels = raster(&code, size, Margin::Four);
        assert_eq!(pixels.len(), size * size);
        let (scale, offset) = placement(&code, size, Margin::Four);
        assert_eq!(scale, size / (code.width() + 8));
        // The leftover is split equally, give or take a pixel.
        let right = size - offset - scale * code.width();
        assert!(right.abs_diff(offset) <= 1, "{size}: {offset} and {right}");
        // Each module is a solid square.
        let (mx, my) = (0, 0);
        assert!(code.is_dark(mx, my), "the finder corner is dark");
        for py in offset..offset + scale {
            for px in offset..offset + scale {
                assert_eq!(pixels[py * size + px], 0);
            }
        }
    }
}

#[test]
fn margin_none_leaves_no_quiet_zone_beyond_the_leftover() {
    let code = make(URL, Level::Medium).unwrap();
    let size = 512;
    let pixels = raster(&code, size, Margin::None);
    let (scale, offset) = placement(&code, size, Margin::None);
    assert_eq!(scale, size / code.width());
    assert!(offset < scale, "less than one module of light edge");
    assert_eq!(
        pixels[offset * size + offset],
        0,
        "the first dark module starts at the edge"
    );
    let (_, four) = placement(&code, size, Margin::Four);
    assert!(four >= 4 * placement(&code, size, Margin::Four).0);
}

#[test]
fn the_svg_has_the_size_and_one_path() {
    let code = make(URL, Level::Medium).unwrap();
    let svg = svg(&code, 512, Margin::Four);
    let total = code.width() + 8;
    assert!(
        svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"512\" height=\"512\"")
    );
    assert!(svg.contains(&format!("viewBox=\"0 0 {total} {total}\"")));
    assert!(svg.contains("shape-rendering=\"crispEdges\""));
    assert_eq!(svg.matches("<path").count(), 1);
    // The first module of the finder pattern is at the margin.
    assert!(svg.contains("d=\"M4 4h7v1h-7z"));
}

#[test]
fn too_long_for_high_suggests_the_highest_level_that_fits() {
    let text = "a".repeat(2000);
    let err = make(&text, Level::High).unwrap_err();
    assert_eq!(
        err,
        MakeError::TooLong {
            level: Level::High,
            fits: Some(Level::Medium)
        }
    );
    assert_eq!(
        err.to_string(),
        "This is too long for High error correction, which holds up to 1,273 characters. \
         Medium error correction fits it."
    );
    assert!(make(&text, Level::Medium).is_ok());

    let text = "a".repeat(2500);
    let err = make(&text, Level::Quartile).unwrap_err();
    assert_eq!(
        err,
        MakeError::TooLong {
            level: Level::Quartile,
            fits: Some(Level::Low)
        }
    );
}

#[test]
fn too_long_for_any_level() {
    let text = "a".repeat(5000);
    for level in Level::ALL {
        let err = make(&text, level).unwrap_err();
        assert_eq!(err, MakeError::TooLongForAny);
        assert_eq!(
            err.to_string(),
            "This is too long for a QR code, which holds up to 2,953 characters."
        );
    }
}

// 7.2 Reading.

#[test]
fn two_codes_side_by_side() {
    let (a, b) = ("first code", "https://example.com/second");
    let (size, gap) = (300, 40);
    let left = raster(&make(a, Level::Medium).unwrap(), size, Margin::Four);
    let right = raster(&make(b, Level::Medium).unwrap(), size, Margin::Four);
    let width = size * 2 + gap;
    let mut image = vec![255u8; width * size];
    for y in 0..size {
        image[y * width..y * width + size].copy_from_slice(&left[y * size..(y + 1) * size]);
        image[y * width + size + gap..(y + 1) * width]
            .copy_from_slice(&right[y * size..(y + 1) * size]);
    }
    let mut found = read(&image, width, size);
    found.sort();
    assert_eq!(found, [a, b]);
}

#[test]
fn an_image_with_no_code() {
    assert!(read(&vec![255u8; 400 * 300], 400, 300).is_empty());
    // A noisy pattern with no finder patterns.
    let noise: Vec<u8> = (0..400 * 300).map(|i| ((i * 7919) % 251) as u8).collect();
    assert!(read(&noise, 400, 300).is_empty());
    assert!(read(&[], 0, 0).is_empty());
}

#[test]
fn large_images_are_scaled_down_before_reading() {
    let code = make(URL, Level::Medium).unwrap();
    let small = raster(&code, 1024, Margin::Four);
    // Place the code in a 4100 × 2100 image.
    let (w, h) = (4100, 2100);
    let mut image = vec![255u8; w * h];
    for y in 0..1024 {
        image[(y + 500) * w + 1500..(y + 500) * w + 1500 + 1024]
            .copy_from_slice(&small[y * 1024..(y + 1) * 1024]);
    }
    assert_eq!(read(&image, w, h), [URL]);
}

#[test]
fn rgba_to_grey_reads_transparency_as_light() {
    assert_eq!(
        grey_from_rgba(&[0, 0, 0, 255, 0, 0, 0, 0, 255, 255, 255, 255]),
        [0, 255, 255]
    );
}

#[test]
fn images_are_checked_by_their_headers() {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend_from_slice(&640u32.to_be_bytes());
    png.extend_from_slice(&480u32.to_be_bytes());
    assert_eq!(check_image(&png), Ok(ImageKind::Png));
    assert_eq!(image_size(ImageKind::Png, &png), Some((640, 480)));

    let mut huge = png[..16].to_vec();
    huge.extend_from_slice(&10_000u32.to_be_bytes());
    huge.extend_from_slice(&7_000u32.to_be_bytes());
    assert_eq!(check_image(&huge), Err(ImageError::TooLarge));

    let gif = b"GIF89a\x20\x03\x58\x02";
    assert_eq!(image_size(ImageKind::Gif, gif), Some((800, 600)));

    // A baseline JPEG: SOI, an APP0 segment, then SOF0 with 300 × 200.
    let jpeg = [
        0xff, 0xd8, 0xff, 0xe0, 0x00, 0x04, 0x00, 0x00, 0xff, 0xc0, 0x00, 0x11, 0x08, 0x00, 0xc8,
        0x01, 0x2c, 0x03, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    assert_eq!(check_image(&jpeg), Ok(ImageKind::Jpeg));
    assert_eq!(image_size(ImageKind::Jpeg, &jpeg), Some((300, 200)));

    assert_eq!(check_image(b"%PDF-1.7\n"), Err(ImageError::NotAnImage));
    assert_eq!(
        ImageError::NotAnImage.to_string(),
        "Only PNG, JPEG, GIF and WebP images can be read."
    );
}
