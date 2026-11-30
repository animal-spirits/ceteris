//! The ADR 0137 tokens in sRGB: the map shader's three, and the two chrome palettes of
//! `ui/tokens.slint` (RFC 0397), whose values a test holds to that file and to WCAG 2.2 AA.

/// `#BCD1DB`.
pub const SEA: [u8; 3] = [0xBC, 0xD1, 0xDB];

/// `#EDEFEA`: around the globe.
pub const PAPER: [u8; 3] = [0xED, 0xEF, 0xEA];

/// `#1C292F`: borders and text.
pub const INK: [u8; 3] = [0x1C, 0x29, 0x2F];

/// A chrome palette, colours as sRGB with alpha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub paper: [u8; 4],
    pub ink: [u8; 4],
    pub sea: [u8; 4],
    /// Borders and chart grids.
    pub rule: [u8; 4],
    /// Behind a control under the pointer.
    pub hover: [u8; 4],
    pub edit: [u8; 4],
    pub fork: [u8; 4],
    /// Opacity of secondary text.
    pub muted: f64,
}

const fn opaque([r, g, b]: [u8; 3]) -> [u8; 4] {
    [r, g, b, 0xFF]
}

/// The Modern Atlas paper theme.
pub const DEFAULT: Palette = Palette {
    paper: opaque(PAPER),
    ink: opaque(INK),
    sea: opaque(SEA),
    rule: [0x1C, 0x29, 0x2F, 0x33],
    hover: [0x1C, 0x29, 0x2F, 0x33],
    edit: [0xAE, 0x24, 0x59, 0xFF],
    fork: [0x5E, 0x45, 0xA3, 0xFF],
    muted: 0.8,
};

/// Black on white, the accents darkened; borders black so every control's edge reads at 3:1.
pub const HIGH_CONTRAST: Palette = Palette {
    paper: [0xFF; 4],
    ink: [0x00, 0x00, 0x00, 0xFF],
    sea: [0xFF; 4],
    rule: [0x00, 0x00, 0x00, 0xFF],
    hover: [0xD6, 0xD6, 0xD6, 0xFF],
    edit: [0x8C, 0x1A, 0x45, 0xFF],
    fork: [0x45, 0x30, 0x7F, 0xFF],
    muted: 1.0,
};

impl Palette {
    /// Under reduced transparency: every translucent colour flattened onto paper.
    pub fn without_transparency(self) -> Self {
        let flat = |c: [u8; 4]| over(c, self.paper);
        Self {
            rule: flat(self.rule),
            hover: flat(self.hover),
            ..self
        }
    }
}

/// `fg` composited over the opaque `bg`, rounded to the nearest byte.
pub fn over(fg: [u8; 4], bg: [u8; 4]) -> [u8; 4] {
    let a = f64::from(fg[3]) / 255.0;
    let mix = |i: usize| (a * f64::from(fg[i]) + (1.0 - a) * f64::from(bg[i])).round() as u8;
    [mix(0), mix(1), mix(2), 0xFF]
}

/// Text at `opacity` over `bg`.
pub fn faded(fg: [u8; 4], opacity: f64, bg: [u8; 4]) -> [u8; 4] {
    over([fg[0], fg[1], fg[2], (opacity * 255.0).round() as u8], bg)
}

/// WCAG 2.2 contrast ratio of two opaque colours, 1 to 21.
pub fn contrast(a: [u8; 4], b: [u8; 4]) -> f64 {
    let luminance = |c: [u8; 4]| {
        let lin = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                libm::pow((v + 0.055) / 1.055, 2.4)
            }
        };
        0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
    };
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every text pairing the chrome draws, as (what, text colour, background).
    fn text_pairs(p: &Palette) -> Vec<(&'static str, [u8; 4], [u8; 4])> {
        let hover = over(p.hover, p.paper);
        let mut v = Vec::new();
        for (bg_name, bg) in [("paper", p.paper), ("sea", p.sea), ("hover", hover)] {
            v.push((bg_name, p.ink, bg));
            v.push((bg_name, faded(p.ink, p.muted, bg), bg));
        }
        v.extend([
            ("edit on paper", p.edit, p.paper),
            ("fork on paper", p.fork, p.paper),
            ("paper on fork", faded(p.paper, p.muted, p.fork), p.fork),
            ("paper on ink", p.paper, p.ink),
        ]);
        v
    }

    #[test]
    fn both_palettes_meet_aa_for_text() {
        for (name, p) in [("default", DEFAULT), ("high contrast", HIGH_CONTRAST)] {
            for p in [p, p.without_transparency()] {
                for (what, fg, bg) in text_pairs(&p) {
                    let c = contrast(fg, bg);
                    assert!(c >= 4.5, "{name}: {what} is {c:.2}:1");
                }
            }
        }
    }

    #[test]
    fn high_contrast_meets_aaa_and_draws_control_edges_at_three_to_one() {
        let p = HIGH_CONTRAST;
        for (what, fg, bg) in text_pairs(&p) {
            let c = contrast(fg, bg);
            assert!(c >= 7.0, "{what} is {c:.2}:1");
        }
        for (what, edge) in [("rule", p.rule), ("ink", p.ink), ("fork", p.fork)] {
            for bg in [p.paper, over(p.hover, p.paper)] {
                let c = contrast(edge, bg);
                assert!(c >= 3.0, "{what} is {c:.2}:1");
            }
        }
    }

    /// The hex literals of one `<color>` token in `ui/tokens.slint`, in source order.
    fn slint_colours(src: &str, name: &str) -> Vec<[u8; 4]> {
        let line = src
            .lines()
            .find(|l| l.contains(&format!("property <color> {name}:")))
            .unwrap_or_else(|| panic!("tokens.slint has no {name}"));
        line.split('#')
            .skip(1)
            .map(|h| {
                let hex: String = h.chars().take_while(char::is_ascii_hexdigit).collect();
                let b = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
                match hex.len() {
                    6 => [b(0), b(2), b(4), 0xFF],
                    8 => [b(0), b(2), b(4), b(6)],
                    n => panic!("{name}: a {n}-digit colour"),
                }
            })
            .collect()
    }

    #[test]
    fn tokens_slint_holds_these_palettes() {
        let src = include_str!("../ui/tokens.slint");
        let (d, h, flat) = (DEFAULT, HIGH_CONTRAST, DEFAULT.without_transparency());
        for (name, expect) in [
            ("paper", vec![h.paper, d.paper]),
            ("ink", vec![h.ink, d.ink]),
            ("sea", vec![h.sea, d.sea]),
            ("rule", vec![h.rule, flat.rule, d.rule]),
            ("hover", vec![h.hover, flat.hover, d.hover]),
            ("edit", vec![h.edit, d.edit]),
            ("fork", vec![h.fork, d.fork]),
        ] {
            assert_eq!(slint_colours(src, name), expect, "{name}");
        }
        let muted = format!(
            "property <float> muted: high-contrast ? {} : {};",
            h.muted, d.muted
        );
        assert!(src.contains(&muted), "tokens.slint lacks `{muted}`");
    }
}
