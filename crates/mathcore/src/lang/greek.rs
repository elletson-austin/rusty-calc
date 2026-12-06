//! The Greek letters, spelled out (docs/design/display.md, decision 3): `theta` is one name,
//! typed in a row and shown as θ in the display column. The tokenizer reads each as a single
//! variable, defined or not, so an undefined `theta` is θ, not t·h·e·t·a; typeset draws the
//! letter. A built-in name that is also a Greek letter keeps its meaning where it has one:
//! `pi` is the constant, `gamma(5)` and `beta(2, 3)` the functions (`gamma` or `beta` with no
//! `(` after it is the letter).

/// Each Greek name and the letter it stands for.
pub const GREEK_LETTERS: [(&str, char); 40] = [
    ("alpha", 'α'),
    ("beta", 'β'),
    ("gamma", 'γ'),
    ("delta", 'δ'),
    ("epsilon", 'ε'),
    ("zeta", 'ζ'),
    ("eta", 'η'),
    ("theta", 'θ'),
    ("iota", 'ι'),
    ("kappa", 'κ'),
    ("lambda", 'λ'),
    ("mu", 'μ'),
    ("nu", 'ν'),
    ("xi", 'ξ'),
    ("omicron", 'ο'),
    ("pi", 'π'),
    ("rho", 'ρ'),
    ("sigma", 'σ'),
    ("tau", 'τ'),
    ("upsilon", 'υ'),
    ("phi", 'φ'),
    ("chi", 'χ'),
    ("psi", 'ψ'),
    ("omega", 'ω'),
    ("Gamma", 'Γ'),
    ("Delta", 'Δ'),
    ("Theta", 'Θ'),
    ("Lambda", 'Λ'),
    ("Xi", 'Ξ'),
    ("Pi", 'Π'),
    ("Sigma", 'Σ'),
    ("Upsilon", 'Υ'),
    ("Phi", 'Φ'),
    ("Psi", 'Ψ'),
    ("Omega", 'Ω'),
    ("varepsilon", 'ϵ'),
    ("vartheta", 'ϑ'),
    ("varphi", 'ϕ'),
    ("varrho", 'ϱ'),
    ("varsigma", 'ς'),
];

/// Greek names the tokenizer doesn't read as one name unless they are defined: `xi` stays
/// x·i (√−1), as it was before Greek names were read (`tests/complex.rs`); defined
/// (`xi = 2`), it is ξ, and `Xi` is always Ξ.
pub const NOT_READ_UNLESS_DEFINED: [&str; 1] = ["xi"];

/// The letter a Greek name stands for: `greek_letter("theta")` is θ.
#[must_use]
pub fn greek_letter(name: &str) -> Option<char> {
    GREEK_LETTERS.iter().find(|(word, _)| *word == name).map(|&(_, letter)| letter)
}

/// The name a Greek letter typed as a character stands for: `greek_name('θ')` is `theta`.
#[must_use]
pub fn greek_name(letter: char) -> Option<&'static str> {
    GREEK_LETTERS.iter().find(|&&(_, l)| l == letter).map(|&(word, _)| word)
}

/// `text` with each Greek character spelled out (`θ = 2` becomes `theta = 2`): typing the
/// letter and typing its name are the same. Used where names are checked as text.
#[must_use]
pub fn spell_greek(text: &str) -> String {
    text.chars().map(|c| greek_name(c).map_or_else(|| c.to_string(), str::to_string)).collect()
}
