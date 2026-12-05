//! The fonts the app bundles (compile-time `include_bytes!`; nothing is downloaded or read
//! from disk at run time). Both are under the SIL Open Font License; the license texts sit
//! beside the files in `assets/fonts/`.
//!
//! - JetBrains Mono, regular, is egui's `Monospace` family: the editor's rows and the 2D
//!   legend. Its italic is the named family [`MONO_ITALIC`].
//! - STIX Two Math is a fallback in every family (so ℝ, ∇, ⚠, ‖, î show everywhere) and the
//!   named family [`MATH`], for the display column's typeset formulas.

use eframe::egui;

pub(crate) const JETBRAINS_REGULAR: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
pub(crate) const JETBRAINS_ITALIC: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Italic.ttf");
pub(crate) const STIX_MATH: &[u8] = include_bytes!("../assets/fonts/STIX2Math.otf");

/// The math font, as a family of its own.
pub const MATH: &str = "STIX Two Math";
/// JetBrains Mono Italic, as a family of its own.
pub const MONO_ITALIC: &str = "JetBrains Mono Italic";

/// The family of the display column's typeset text.
pub fn math_family() -> egui::FontFamily {
    egui::FontFamily::Name(MATH.into())
}

/// The family of italic monospace text (the legend's variables).
pub fn mono_italic_family() -> egui::FontFamily {
    egui::FontFamily::Name(MONO_ITALIC.into())
}

/// Install the fonts into `ctx`. Called once.
pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in
        [("JetBrains Mono", JETBRAINS_REGULAR), (MONO_ITALIC, JETBRAINS_ITALIC), (MATH, STIX_MATH)]
    {
        let _ =
            fonts.font_data.insert(name.to_owned(), std::sync::Arc::new(egui::FontData::from_static(bytes)));
    }
    // JetBrains Mono first in Monospace, STIX Two Math last in both built-in families
    fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "JetBrains Mono".to_owned());
    for family in [egui::FontFamily::Monospace, egui::FontFamily::Proportional] {
        fonts.families.entry(family).or_default().push(MATH.to_owned());
    }
    let _ = fonts.families.insert(math_family(), vec![MATH.to_owned()]);
    let _ = fonts.families.insert(
        mono_italic_family(),
        vec![MONO_ITALIC.to_owned(), "JetBrains Mono".to_owned(), MATH.to_owned()],
    );
    ctx.set_fonts(fonts);
}
