//! Halal Design Kit (HDK) - Theme Tokens, RTL Direction & CSS Variable Exporter.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorMode {
    EmeraldDark,
    GoldLight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Rtl,
    Ltr,
}

impl Direction {
    pub fn as_html_attr(self) -> &'static str {
        match self {
            Self::Rtl => "rtl",
            Self::Ltr => "ltr",
        }
    }

    pub fn for_locale(lang: &str) -> Self {
        match lang.trim().to_lowercase().as_str() {
            "ar" | "ur" | "fa" | "he" => Self::Rtl,
            _ => Self::Ltr,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeTokens {
    pub mode: ColorMode,
    pub direction: Direction,
    pub bg_primary: &'static str,
    pub bg_surface: &'static str,
    pub accent_emerald: &'static str,
    pub accent_gold: &'static str,
    pub text_primary: &'static str,
    pub text_secondary: &'static str,
    pub radius_sm_px: u32,
    pub radius_md_px: u32,
    pub radius_lg_px: u32,
    pub font_family: &'static str,
}

impl ThemeTokens {
    pub fn emerald_dark(direction: Direction) -> Self {
        Self {
            mode: ColorMode::EmeraldDark,
            direction,
            bg_primary: "#041a14",
            bg_surface: "#0a2e23",
            accent_emerald: "#10b981",
            accent_gold: "#d4af37",
            text_primary: "#f0f7f4",
            text_secondary: "#9ec4b5",
            radius_sm_px: 6,
            radius_md_px: 12,
            radius_lg_px: 18,
            font_family: "'Cairo', 'Outfit', system-ui, sans-serif",
        }
    }

    pub fn gold_light(direction: Direction) -> Self {
        Self {
            mode: ColorMode::GoldLight,
            direction,
            bg_primary: "#faf7f0",
            bg_surface: "#ffffff",
            accent_emerald: "#0d4d3a",
            accent_gold: "#b8860b",
            text_primary: "#0d261d",
            text_secondary: "#4a6359",
            radius_sm_px: 6,
            radius_md_px: 12,
            radius_lg_px: 18,
            font_family: "'Cairo', 'Outfit', system-ui, sans-serif",
        }
    }

    pub fn to_css_variables(&self) -> String {
        format!(
            ":root {{\n  --hdk-bg: {};\n  --hdk-surface: {};\n  --hdk-emerald: {};\n  --hdk-gold: {};\n  --hdk-text: {};\n  --hdk-text-muted: {};\n  --hdk-radius-sm: {}px;\n  --hdk-radius-md: {}px;\n  --hdk-radius-lg: {}px;\n  --hdk-font: {};\n  direction: {};\n}}\n",
            self.bg_primary,
            self.bg_surface,
            self.accent_emerald,
            self.accent_gold,
            self.text_primary,
            self.text_secondary,
            self.radius_sm_px,
            self.radius_md_px,
            self.radius_lg_px,
            self.font_family,
            self.direction.as_html_attr()
        )
    }
}
