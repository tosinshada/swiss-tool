//! Checks on what goes into the release executable: the icon and the version details.

/// The committed icon, made by `scripts/make-icon.ps1`.
const ICO: &[u8] = include_bytes!("../../../assets/logo/swiss-tool.ico");

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

#[test]
fn the_icon_holds_every_size_windows_asks_for() {
    assert_eq!(u16_at(ICO, 0), 0, "reserved");
    assert_eq!(u16_at(ICO, 2), 1, "an icon, not a cursor");
    let count = usize::from(u16_at(ICO, 4));
    let mut sizes = Vec::new();
    for i in 0..count {
        let entry = 6 + 16 * i;
        let side = match ICO[entry] {
            0 => 256,
            n => u32::from(n),
        };
        assert_eq!(ICO[entry + 1], ICO[entry], "square images");
        assert_eq!(u16_at(ICO, entry + 6), 32, "32 bits per pixel at {side}");
        let len = u32_at(ICO, entry + 8) as usize;
        let offset = u32_at(ICO, entry + 12) as usize;
        assert!(
            offset + len <= ICO.len(),
            "image {side} lies inside the file"
        );
        // Each image is a BITMAPINFOHEADER: width, then the image and mask heights stacked.
        assert_eq!(u32_at(ICO, offset), 40);
        assert_eq!(u32_at(ICO, offset + 4), side);
        assert_eq!(u32_at(ICO, offset + 8), side * 2);
        sizes.push(side);
    }
    assert_eq!(sizes, [16, 20, 24, 32, 40, 48, 64, 256]);
}

#[test]
fn the_icon_is_the_opaque_blue_tile_at_its_centre() {
    // The 32-pixel image: its centre row starts on the tile, which is the accent blue.
    let entry = 6 + 16 * 3;
    assert_eq!(ICO[entry], 32);
    let offset = u32_at(ICO, entry + 12) as usize + 40;
    // Bottom-up BGRA rows; row 16 from the bottom, column 3 is inside the tile's edge.
    let px = offset + (16 * 32 + 3) * 4;
    assert_eq!(&ICO[px..px + 4], &[0xb8, 0x5f, 0x00, 0xff]);
}
