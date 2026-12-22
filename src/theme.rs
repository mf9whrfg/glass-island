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
            glass_rgb: (0.055, 0.071, 0.098),
            glass_alpha_live: 0.54,
            glass_alpha_fallback: 0.88,
            ink_primary: c(0.96, 0.97, 0.99, 0.98),
            ink_secondary: c(0.66, 0.72, 0.79, 0.88),
            accent: c(0.35, 0.78, 0.98, 1.0),
            accent_soft: c(0.35, 0.78, 0.98, 0.20),
            status_ok: c(0.20, 0.83, 0.60, 1.0),
            status_warn: c(0.96, 0.62, 0.04, 1.0),
            chip_bg: c(1.0, 1.0, 1.0, 0.09),
            chip_border: c(1.0, 1.0, 1.0, 0.16),
            hairline: c(1.0, 1.0, 1.0, 0.09),
            meniscus_top: c(1.0, 1.0, 1.0, 0.18),
            meniscus_bottom: c(1.0, 1.0, 1.0, 0.06),
            rim_top: c(1.0, 1.0, 1.0, 0.44),
            rim_mid: c(1.0, 1.0, 1.0, 0.14),
            rim_bottom: c(1.0, 1.0, 1.0, 0.22),
            shadow_alpha: 0.16,
        },
        ThemeId::Frost => ThemePalette {
            glass_rgb: (0.93, 0.955, 0.985),
            glass_alpha_live: 0.76,
            glass_alpha_fallback: 0.94,
            ink_primary: c(0.055, 0.09, 0.15, 0.96),
            ink_secondary: c(0.27, 0.34, 0.43, 0.92),
            accent: c(0.04, 0.39, 0.81, 1.0),
            accent_soft: c(0.04, 0.39, 0.81, 0.15),
            status_ok: c(0.05, 0.56, 0.38, 1.0),
            status_warn: c(0.76, 0.43, 0.02, 1.0),
            chip_bg: c(0.06, 0.10, 0.18, 0.08),
            chip_border: c(0.06, 0.10, 0.18, 0.16),
            hairline: c(0.06, 0.10, 0.18, 0.11),
            meniscus_top: c(1.0, 1.0, 1.0, 0.52),
            meniscus_bottom: c(1.0, 1.0, 1.0, 0.18),
            rim_top: c(1.0, 1.0, 1.0, 0.82),
            rim_mid: c(0.70, 0.78, 0.88, 0.36),
            rim_bottom: c(0.45, 0.55, 0.68, 0.32),
            shadow_alpha: 0.14,
        },
        ThemeId::Graphite => ThemePalette {
            glass_rgb: (0.09, 0.086, 0.105),
            glass_alpha_live: 0.58,
            glass_alpha_fallback: 0.90,
            ink_primary: c(0.97, 0.96, 0.95, 0.98),
            ink_secondary: c(0.73, 0.70, 0.68, 0.88),
            accent: c(0.96, 0.65, 0.14, 1.0),
            accent_soft: c(0.96, 0.65, 0.14, 0.20),
            status_ok: c(0.24, 0.82, 0.58, 1.0),
            status_warn: c(0.96, 0.45, 0.35, 1.0),
            chip_bg: c(1.0, 0.98, 0.95, 0.09),
            chip_border: c(1.0, 0.98, 0.95, 0.16),
            hairline: c(1.0, 0.98, 0.95, 0.09),
            meniscus_top: c(1.0, 0.98, 0.95, 0.16),
            meniscus_bottom: c(1.0, 0.98, 0.95, 0.05),
            rim_top: c(1.0, 0.97, 0.92, 0.40),
            rim_mid: c(1.0, 0.97, 0.92, 0.14),
            rim_bottom: c(1.0, 0.97, 0.92, 0.22),
            shadow_alpha: 0.17,
        },
        ThemeId::Emerald => ThemePalette {
            glass_rgb: (0.043, 0.090, 0.078),
            glass_alpha_live: 0.56,
            glass_alpha_fallback: 0.89,
            ink_primary: c(0.94, 0.98, 0.97, 0.98),
            ink_secondary: c(0.61, 0.76, 0.71, 0.88),
            accent: c(0.20, 0.83, 0.60, 1.0),
            accent_soft: c(0.20, 0.83, 0.60, 0.20),
            status_ok: c(0.35, 0.78, 0.98, 1.0),
            status_warn: c(0.96, 0.62, 0.04, 1.0),
            chip_bg: c(0.90, 1.0, 0.96, 0.09),
            chip_border: c(0.90, 1.0, 0.96, 0.16),
            hairline: c(0.90, 1.0, 0.96, 0.09),
            meniscus_top: c(0.90, 1.0, 0.96, 0.17),
            meniscus_bottom: c(0.90, 1.0, 0.96, 0.05),
            rim_top: c(0.90, 1.0, 0.96, 0.42),
            rim_mid: c(0.90, 1.0, 0.96, 0.14),
            rim_bottom: c(0.90, 1.0, 0.96, 0.22),
            shadow_alpha: 0.17,
        },
    }
}
