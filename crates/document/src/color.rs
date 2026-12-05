//! A plot's color, and how a file writes it. Moved out of plot.rs, which is over its cap.

/// Red, green, blue, each 0..1.
///
/// Files store colors as `#rrggbb` (8 bits per channel), so the palette and every color
/// typed with `color #rrggbb` are exact multiples of 1/255: they survive a save and open.
pub type Color = [f32; 3];

/// A color from 0–255 channels: `rgb(0x5c, 0x9e, 0xfa)`.
#[must_use]
pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

/// `#rrggbb`, each channel rounded to the nearest of 0–255.
#[must_use]
pub fn color_to_hex(color: Color) -> String {
    let [r, g, b] = color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// `#rrggbb` (either case) → a color; `None` for anything else.
#[must_use]
pub fn color_from_hex(text: &str) -> Option<Color> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some(rgb(channel(0)?, channel(2)?, channel(4)?))
}
