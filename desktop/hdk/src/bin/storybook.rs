//! Halal Design Kit (HDK) Storybook Specimen Generator.
//! Generates a standalone HTML/CSS specimen by default; launches GTK4/libadwaita window with `--features gtk-ui`.

use halal_hdk::{
    icons, ButtonVariant, CalculationMethod, Direction, HalalButton, HalalCard, HalalInput,
    HalalSwitch, HijriConverter, InputType, PrayerCalculator, ThemeTokens,
};
use std::env;
use std::fs;

pub fn generate_specimen_html(lang: &str) -> String {
    let dir = Direction::for_locale(lang);
    let theme = ThemeTokens::emerald_dark(dir);
    let calc = PrayerCalculator::new(
        30.0444,
        31.2357,
        2.0,
        CalculationMethod::EgyptianGeneralAuthority,
    );
    let sched = calc.calculate_times(2026, 12, 26);
    let hijri = HijriConverter::gregorian_to_hijri(2026, 12, 26);

    let btn_primary = HalalButton::new("Primary Action", ButtonVariant::Primary, false);
    let btn_gold = HalalButton::new("Prayer-Aware Action", ButtonVariant::Gold, true);
    let btn_danger = HalalButton::new("Revoke", ButtonVariant::Danger, false);

    let mut input = HalalInput::new("Search Quran...", InputType::Search);
    input.set_state("success");
    let sw = HalalSwitch::new(true).with_label("Adhan Notifications");

    let mut card = HalalCard::new(2, true);
    card.push_html(format!(
        "<h2>Halal Design Kit (HDK) v2.0 Specimen</h2>\
        <p>{} {} {} ({} {} {})</p>\
        <p>Cairo Prayer Schedule — Fajr {:02}:{:02} | Dhuhr {:02}:{:02} | Maghrib {:02}:{:02}</p>\
        <div class=\"row\">{}{}{}</div><div class=\"row\">{}{}</div>",
        hijri.day,
        hijri.month_name_ar,
        hijri.year,
        hijri.day,
        hijri.month_name_en,
        hijri.year,
        sched.fajr.0,
        sched.fajr.1,
        sched.dhuhr.0,
        sched.dhuhr.1,
        sched.maghrib.0,
        sched.maghrib.1,
        btn_primary.render_html(),
        btn_gold.render_html(),
        btn_danger.render_html(),
        input.render_html(),
        sw.render_html()
    ));

    let icon_html: String = icons::list_icons()
        .iter()
        .filter_map(|name| {
            icons::get_icon_svg(name)
                .map(|svg| format!("<div class=\"icon-item\">{svg}<span>{name}</span></div>"))
        })
        .collect();

    format!(
        "<!DOCTYPE html><html lang=\"{lang}\" dir=\"{}\"><head><meta charset=\"utf-8\"><title>Halal OS HDK Storybook</title><style>{}body{{background:var(--hdk-bg);color:var(--hdk-text);font-family:var(--hdk-font);padding:24px;}}.row{{display:flex;gap:12px;margin:12px 0;flex-wrap:wrap;}}.icon-grid{{display:flex;gap:16px;margin-top:16px;}}.icon-item{{display:flex;flex-direction:column;align-items:center;width:72px;}}</style></head><body>{}<div class=\"icon-grid\">{icon_html}</div></body></html>",
        dir.as_html_attr(),
        theme.to_css_variables(),
        card.render_html()
    )
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let lang = args
        .windows(2)
        .find(|w| w[0] == "--lang")
        .map(|w| w[1].as_str())
        .unwrap_or("ar");
    let html = generate_specimen_html(lang);
    if let Some(out) = args.windows(2).find(|w| w[0] == "--out").map(|w| &w[1]) {
        fs::write(out, html).expect("write storybook html");
        println!("Wrote HDK storybook specimen to {}", out);
    } else {
        println!("{}", html);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storybook_renders_valid_html_specimen() {
        let html = generate_specimen_html("ar");
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("dir=\"rtl\""));
        assert!(html.contains("Halal Design Kit (HDK) v2.0 Specimen"));
        assert!(html.contains("<svg"));
    }
}
