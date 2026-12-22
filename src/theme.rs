use serde::{Deserialize, Serialize};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DesignStyle {
    #[default]
    LiquidGlass,
    Material,
    Spatial,
}

impl DesignStyle {
    pub fn i18n_key(self) -> &'static str {
        match self {
            DesignStyle::LiquidGlass => "style_liquid",
            DesignStyle::Material => "style_material",
            DesignStyle::Spatial => "style_spatial",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StyleTokens {
    pub radius_collapsed: f32,
    pub radius_collapsed_hover: f32,
    pub radius_expanded: f32,
    pub radius_tab: f32,
    pub radius_chip: f32,
    pub radius_row: f32,
    pub tab_border: bool,
    pub hover_glow_alpha: f32,
}

pub fn style_tokens(style: DesignStyle) -> StyleTokens {
    match style {
        DesignStyle::LiquidGlass => StyleTokens {
            radius_collapsed: 17.0,
            radius_collapsed_hover: 19.0,
            radius_expanded: 22.0,
            radius_tab: 11.0,
            radius_chip: 9.0,
            radius_row: 11.0,
            tab_border: true,
            hover_glow_alpha: 0.10,
        },
        DesignStyle::Material => StyleTokens {
            radius_collapsed: 17.0,
            radius_collapsed_hover: 19.0,
            radius_expanded: 24.0,
            radius_tab: 13.5,
            radius_chip: 10.0,
            radius_row: 14.0,
            tab_border: false,
            hover_glow_alpha: 0.0,
        },
        DesignStyle::Spatial => StyleTokens {
            radius_collapsed: 17.0,
            radius_collapsed_hover: 19.0,
            radius_expanded: 28.0,
            radius_tab: 13.5,
            radius_chip: 14.0,
            radius_row: 14.0,
            tab_border: true,
            hover_glow_alpha: 0.14,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeId {
    #[default]
    Obsidian,
    Frost,
    Graphite,
    Emerald,
}

impl ThemeId {
    pub fn i18n_key(self) -> &'static str {
        match self {
            ThemeId::Obsidian => "theme_obsidian",
            ThemeId::Frost => "theme_frost",
            ThemeId::Graphite => "theme_graphite",
            ThemeId::Emerald => "theme_emerald",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub glass_rgb: (f32, f32, f32),
    pub glass_alpha_live: f32,
    pub glass_alpha_fallback: f32,
    pub ink_primary: D2D1_COLOR_F,
    pub ink_secondary: D2D1_COLOR_F,
    pub accent: D2D1_COLOR_F,
    pub accent_soft: D2D1_COLOR_F,
    pub status_ok: D2D1_COLOR_F,
    pub status_warn: D2D1_COLOR_F,
    pub chip_bg: D2D1_COLOR_F,
    pub chip_border: D2D1_COLOR_F,
    pub hairline: D2D1_COLOR_F,
    pub meniscus_top: D2D1_COLOR_F,
    pub meniscus_bottom: D2D1_COLOR_F,
    pub rim_top: D2D1_COLOR_F,
    pub rim_mid: D2D1_COLOR_F,
    pub rim_bottom: D2D1_COLOR_F,
    pub shadow_alpha: f32,
}

pub const fn c(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

pub fn with_alpha(col: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: col.r,
        g: col.g,
        b: col.b,
        a,
    }
}

pub fn palette(id: ThemeId) -> ThemePalette {
    match id {
        ThemeId::Obsidian => ThemePalette {
            glass_rgb: (0.055, 0.071, 0.102),
            glass_alpha_live: 0.42,
            glass_alpha_fallback: 0.88,
            ink_primary: c(0.97, 0.98, 1.0, 0.98),
            ink_secondary: c(0.74, 0.80, 0.86, 0.92),
            accent: c(0.38, 0.80, 0.99, 1.0),
            accent_soft: c(0.38, 0.80, 0.99, 0.22),
            status_ok: c(0.22, 0.86, 0.62, 1.0),
            status_warn: c(0.98, 0.65, 0.10, 1.0),
            chip_bg: c(1.0, 1.0, 1.0, 0.10),
            chip_border: c(1.0, 1.0, 1.0, 0.18),
            hairline: c(1.0, 1.0, 1.0, 0.10),
            meniscus_top: c(1.0, 1.0, 1.0, 0.15),
            meniscus_bottom: c(0.68, 0.86, 1.0, 0.07),
            rim_top: c(1.0, 1.0, 1.0, 0.52),
            rim_mid: c(1.0, 1.0, 1.0, 0.16),
            rim_bottom: c(0.76, 0.88, 1.0, 0.26),
            shadow_alpha: 0.13,
        },
        ThemeId::Frost => ThemePalette {
            glass_rgb: (0.94, 0.96, 0.99),
            glass_alpha_live: 0.62,
            glass_alpha_fallback: 0.93,
            ink_primary: c(0.05, 0.08, 0.14, 0.97),
            ink_secondary: c(0.22, 0.29, 0.38, 0.94),
            accent: c(0.03, 0.38, 0.82, 1.0),
            accent_soft: c(0.03, 0.38, 0.82, 0.15),
            status_ok: c(0.05, 0.55, 0.36, 1.0),
            status_warn: c(0.74, 0.41, 0.02, 1.0),
            chip_bg: c(0.05, 0.09, 0.18, 0.08),
            chip_border: c(0.05, 0.09, 0.18, 0.16),
            hairline: c(0.05, 0.09, 0.18, 0.11),
            meniscus_top: c(1.0, 1.0, 1.0, 0.44),
            meniscus_bottom: c(0.72, 0.84, 0.98, 0.16),
            rim_top: c(1.0, 1.0, 1.0, 0.88),
            rim_mid: c(0.74, 0.82, 0.92, 0.38),
            rim_bottom: c(0.42, 0.54, 0.68, 0.34),
            shadow_alpha: 0.11,
        },
        ThemeId::Graphite => ThemePalette {
            glass_rgb: (0.09, 0.086, 0.108),
            glass_alpha_live: 0.45,
            glass_alpha_fallback: 0.90,
            ink_primary: c(0.98, 0.97, 0.96, 0.98),
            ink_secondary: c(0.78, 0.75, 0.73, 0.92),
            accent: c(0.97, 0.67, 0.18, 1.0),
            accent_soft: c(0.97, 0.67, 0.18, 0.21),
            status_ok: c(0.24, 0.84, 0.60, 1.0),
            status_warn: c(0.97, 0.47, 0.37, 1.0),
            chip_bg: c(1.0, 0.98, 0.95, 0.10),
            chip_border: c(1.0, 0.98, 0.95, 0.18),
            hairline: c(1.0, 0.98, 0.95, 0.10),
            meniscus_top: c(1.0, 0.98, 0.95, 0.14),
            meniscus_bottom: c(1.0, 0.86, 0.68, 0.06),
            rim_top: c(1.0, 0.97, 0.92, 0.48),
            rim_mid: c(1.0, 0.97, 0.92, 0.15),
            rim_bottom: c(1.0, 0.90, 0.78, 0.24),
            shadow_alpha: 0.14,
        },
        ThemeId::Emerald => ThemePalette {
            glass_rgb: (0.043, 0.092, 0.080),
            glass_alpha_live: 0.44,
            glass_alpha_fallback: 0.89,
            ink_primary: c(0.95, 0.99, 0.97, 0.98),
            ink_secondary: c(0.68, 0.82, 0.77, 0.92),
            accent: c(0.22, 0.86, 0.62, 1.0),
            accent_soft: c(0.22, 0.86, 0.62, 0.21),
            status_ok: c(0.38, 0.80, 0.99, 1.0),
            status_warn: c(0.97, 0.65, 0.08, 1.0),
            chip_bg: c(0.90, 1.0, 0.96, 0.10),
            chip_border: c(0.90, 1.0, 0.96, 0.18),
            hairline: c(0.90, 1.0, 0.96, 0.10),
            meniscus_top: c(0.92, 1.0, 0.97, 0.15),
            meniscus_bottom: c(0.45, 0.92, 0.76, 0.07),
            rim_top: c(0.92, 1.0, 0.97, 0.50),
            rim_mid: c(0.92, 1.0, 0.97, 0.15),
            rim_bottom: c(0.56, 0.94, 0.80, 0.24),
            shadow_alpha: 0.14,
        },
    }
}

pub fn interactive_fill(pal: &ThemePalette, is_light: bool, hovered: bool, pressed: bool) -> D2D1_COLOR_F {
    if pressed {
        if is_light {
            c(0.05, 0.09, 0.18, 0.16)
        } else {
            c(1.0, 1.0, 1.0, 0.19)
        }
    } else if hovered {
        if is_light {
            c(0.05, 0.09, 0.18, 0.10)
        } else {
            c(1.0, 1.0, 1.0, 0.12)
        }
    } else {
        pal.chip_bg
    }
}

#[cfg(test)]
fn rel_luminance(col: D2D1_COLOR_F) -> f32 {
    let ch = |v: f32| {
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(col.r) + 0.7152 * ch(col.g) + 0.0722 * ch(col.b)
}

#[cfg(test)]
fn contrast_ratio(fg: D2D1_COLOR_F, bg: D2D1_COLOR_F) -> f32 {
    let l1 = rel_luminance(fg);
    let l2 = rel_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_themes_keep_readable_contrast() {
        for id in [
            ThemeId::Obsidian,
            ThemeId::Frost,
            ThemeId::Graphite,
            ThemeId::Emerald,
        ] {
            let p = palette(id);
            let bg = c(p.glass_rgb.0, p.glass_rgb.1, p.glass_rgb.2, 1.0);
            let primary = contrast_ratio(p.ink_primary, bg);
            let secondary = contrast_ratio(p.ink_secondary, bg);
            assert!(
                primary >= 7.0,
                "{:?} primary contrast too low: {:.2}",
                id,
                primary
            );
            assert!(
                secondary >= 4.5,
                "{:?} secondary contrast too low: {:.2}",
                id,
                secondary
            );
        }
    }
}
