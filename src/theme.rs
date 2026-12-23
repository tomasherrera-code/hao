use ratatui::style::Color;

/// Available minimalist color themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeId {
    Chill,
    Coffee,
    Matcha,
}

impl ThemeId {
    pub fn next(self) -> Self {
        match self {
            Self::Chill => Self::Coffee,
            Self::Coffee => Self::Matcha,
            Self::Matcha => Self::Chill,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Chill => "Chill",
            Self::Coffee => "Coffee",
            Self::Matcha => "Matcha",
        }
    }
}

/// Blends an overlay RGB color over a base RGB color with simulated alpha opacity in `0.0..=1.0`.
pub fn blend_rgb(base: Color, overlay: Color, alpha: f32) -> Color {
    match (base, overlay) {
        (Color::Rgb(br, bg, bb), Color::Rgb(or, og, ob)) => {
            let a = alpha.clamp(0.0, 1.0);
            let mix = |b: u8, o: u8| -> u8 {
                ((b as f32) * (1.0 - a) + (o as f32) * a).round() as u8
            };
            Color::Rgb(mix(br, or), mix(bg, og), mix(bb, ob))
        }
        _ => overlay,
    }
}

/// Semantic color tokens for the TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub id: ThemeId,
    pub bg: Color,
    pub surface: Color,
    /// Translucent-tinted selection cursor background.
    pub selection_bg: Color,
    /// Subtle brighter accent bar on the left edge of the active cursor row.
    pub selection_bar: Color,
    pub border: Color,
    pub text: Color,
    pub text_muted: Color,
    /// Primary theme color used for removable packages, active tabs, and focus.
    pub accent: Color,
    pub accent_dim: Color,
    /// Fixed red role for protected system packages.
    pub system_red: Color,
    pub success: Color,
}

impl Theme {
    pub fn from_id(id: ThemeId) -> Self {
        let (bg, surface, border, text, text_muted, accent, accent_dim, system_red, success) =
            match id {
                ThemeId::Chill => (
                    Color::Rgb(23, 19, 22),
                    Color::Rgb(30, 24, 28),
                    Color::Rgb(68, 50, 59),
                    Color::Rgb(245, 236, 239),
                    Color::Rgb(158, 137, 146),
                    Color::Rgb(244, 166, 184),
                    Color::Rgb(201, 124, 144),
                    Color::Rgb(232, 93, 104),
                    Color::Rgb(152, 212, 166),
                ),
                ThemeId::Coffee => (
                    Color::Rgb(24, 19, 16),
                    Color::Rgb(33, 26, 21),
                    Color::Rgb(74, 58, 46),
                    Color::Rgb(244, 236, 228),
                    Color::Rgb(161, 142, 126),
                    Color::Rgb(230, 195, 156),
                    Color::Rgb(184, 139, 94),
                    Color::Rgb(229, 91, 85),
                    Color::Rgb(163, 201, 139),
                ),
                ThemeId::Matcha => (
                    Color::Rgb(18, 24, 20),
                    Color::Rgb(25, 33, 28),
                    Color::Rgb(49, 66, 54),
                    Color::Rgb(236, 243, 236),
                    Color::Rgb(136, 158, 139),
                    Color::Rgb(158, 201, 143),
                    Color::Rgb(115, 163, 101),
                    Color::Rgb(232, 93, 93),
                    Color::Rgb(180, 223, 158),
                ),
            };

        Self {
            id,
            bg,
            surface,
            selection_bg: blend_rgb(bg, accent, 0.16),
            selection_bar: blend_rgb(bg, accent, 0.72),
            border,
            text,
            text_muted,
            accent,
            accent_dim,
            system_red,
            success,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_cycles_through_all_three() {
        let t = ThemeId::Chill;
        assert_eq!(t.next(), ThemeId::Coffee);
        assert_eq!(t.next().next(), ThemeId::Matcha);
        assert_eq!(t.next().next().next(), ThemeId::Chill);
    }

    #[test]
    fn themes_have_distinct_accents_and_translucent_selection() {
        let chill = Theme::from_id(ThemeId::Chill);
        let coffee = Theme::from_id(ThemeId::Coffee);
        let matcha = Theme::from_id(ThemeId::Matcha);

        assert_ne!(chill.accent, coffee.accent);
        assert_ne!(coffee.accent, matcha.accent);
        assert_ne!(chill.accent, matcha.accent);

        for theme in [chill, coffee, matcha] {
            assert_ne!(theme.system_red, theme.accent);
            assert_ne!(theme.selection_bg, theme.bg);
            assert_ne!(theme.selection_bg, theme.accent);
        }
    }

    #[test]
    fn blend_rgb_interpolates_alpha() {
        let base = Color::Rgb(0, 0, 0);
        let overlay = Color::Rgb(200, 100, 50);
        assert_eq!(blend_rgb(base, overlay, 0.25), Color::Rgb(50, 25, 13));
    }
}
