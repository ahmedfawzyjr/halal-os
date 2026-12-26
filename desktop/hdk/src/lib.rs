pub mod button;
pub mod card;
pub mod hijri;
pub mod icons;
pub mod input;
pub mod prayer;
pub mod switch;
pub mod theme;

pub use button::{ButtonVariant, HalalButton};
pub use card::HalalCard;
pub use hijri::{HijriConverter, HijriDate};
pub use input::{HalalInput, InputState, InputType};
pub use prayer::{CalculationMethod, PrayerCalculator, PrayerSchedule};
pub use switch::HalalSwitch;
pub use theme::{ColorMode, Direction, ThemeTokens};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_tokens_and_rtl_export() {
        let rtl = ThemeTokens::emerald_dark(Direction::for_locale("ar"));
        assert_eq!(rtl.direction, Direction::Rtl);
        let css = rtl.to_css_variables();
        assert!(css.contains("--hdk-emerald: #10b981;"));
        assert!(css.contains("direction: rtl;"));

        let light = ThemeTokens::gold_light(Direction::for_locale("en"));
        assert_eq!(light.direction, Direction::Ltr);
    }

    #[test]
    fn component_states_and_html_rendering() {
        let mut btn = HalalButton::new("Save & Exit", ButtonVariant::Gold, true);
        let html = btn.render_html();
        assert!(html.contains("halal-btn-gold"));
        assert!(html.contains("Save &amp; Exit"));
        assert!(html.contains("data-prayer-aware=\"true\""));
        btn.set_disabled(true);
        assert!(btn.render_html().contains("aria-disabled=\"true\""));

        let mut card = HalalCard::new(3, true);
        card.push_html(html);
        let c_html = card.render_html();
        assert!(c_html.contains("elevation-3"));
        assert!(c_html.contains("glass-panel-elevated"));

        let mut input = HalalInput::new("Email", InputType::Text);
        input.set_text("user@halalos.org");
        input.set_state("error");
        assert!(input.render_html().contains("aria-invalid=\"true\""));

        let mut sw = HalalSwitch::new(false).with_label("Adhan Alert");
        assert!(sw.toggle());
        assert!(sw.render_html().contains("aria-checked=\"true\""));
    }

    #[test]
    fn icons_library_valid_svgs() {
        for name in icons::list_icons() {
            let svg = icons::get_icon_svg(name).expect("icon svg");
            assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
        }
    }
}
