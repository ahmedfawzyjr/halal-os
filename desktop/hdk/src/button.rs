//! Halal Design Kit (HDK) - Button Component (pure-Rust core + optional GTK4 binding).

#[cfg(feature = "gtk-ui")]
use gtk4::prelude::*;
#[cfg(feature = "gtk-ui")]
use gtk4::Button;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Gold,
    Danger,
}

impl ButtonVariant {
    pub fn css_class(self) -> &'static str {
        match self {
            Self::Primary => "halal-btn-primary",
            Self::Secondary => "halal-btn-secondary",
            Self::Ghost => "halal-btn-ghost",
            Self::Gold => "halal-btn-gold",
            Self::Danger => "halal-btn-danger",
        }
    }
}

pub struct HalalButton {
    label: String,
    variant: ButtonVariant,
    prayer_aware: bool,
    disabled: bool,
    #[cfg(feature = "gtk-ui")]
    widget: Button,
}

impl HalalButton {
    pub fn new(label: &str, variant: ButtonVariant, prayer_aware: bool) -> Self {
        #[cfg(feature = "gtk-ui")]
        let widget = {
            let b = Button::builder()
                .label(label)
                .css_classes(vec![variant.css_class().to_string()])
                .build();
            if prayer_aware {
                b.add_css_class("prayer-aware");
            }
            b
        };
        Self {
            label: label.to_string(),
            variant,
            prayer_aware,
            disabled: false,
            #[cfg(feature = "gtk-ui")]
            widget,
        }
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn set_label(&mut self, label: &str) {
        self.label = label.to_string();
        #[cfg(feature = "gtk-ui")]
        self.widget.set_label(label);
    }

    pub fn is_prayer_aware(&self) -> bool {
        self.prayer_aware
    }

    pub fn set_prayer_aware(&mut self, enabled: bool) {
        self.prayer_aware = enabled;
        #[cfg(feature = "gtk-ui")]
        if enabled {
            self.widget.add_css_class("prayer-aware");
        } else {
            self.widget.remove_css_class("prayer-aware");
        }
    }

    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
        #[cfg(feature = "gtk-ui")]
        self.widget.set_sensitive(!disabled);
    }

    pub fn render_html(&self) -> String {
        let mut classes = vec!["halal-btn", self.variant.css_class()];
        if self.prayer_aware {
            classes.push("prayer-aware");
        }
        let disabled_attr = if self.disabled {
            " disabled aria-disabled=\"true\""
        } else {
            ""
        };
        let prayer_attr = if self.prayer_aware {
            " data-prayer-aware=\"true\""
        } else {
            ""
        };
        format!(
            "<button type=\"button\" class=\"{}\"{}{}>{}</button>",
            classes.join(" "),
            disabled_attr,
            prayer_attr,
            escape_html(&self.label)
        )
    }

    #[cfg(feature = "gtk-ui")]
    pub fn as_widget(&self) -> &Button {
        &self.widget
    }
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
