//! Halal Design Kit (HDK) - Toggle Switch Component (pure-Rust core + optional GTK4 binding).

#[cfg(feature = "gtk-ui")]
use gtk4::prelude::*;
#[cfg(feature = "gtk-ui")]
use gtk4::Switch;

pub struct HalalSwitch {
    active: bool,
    label: String,
    #[cfg(feature = "gtk-ui")]
    widget: Switch,
}

impl HalalSwitch {
    pub fn new(active: bool) -> Self {
        #[cfg(feature = "gtk-ui")]
        let widget = Switch::builder()
            .active(active)
            .css_classes(vec!["halal-switch".to_string()])
            .build();
        Self {
            active,
            label: String::new(),
            #[cfg(feature = "gtk-ui")]
            widget,
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn is_active(&self) -> bool {
        #[cfg(feature = "gtk-ui")]
        {
            self.widget.is_active()
        }
        #[cfg(not(feature = "gtk-ui"))]
        {
            self.active
        }
    }

    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        #[cfg(feature = "gtk-ui")]
        self.widget.set_active(active);
    }

    pub fn toggle(&mut self) -> bool {
        let next = !self.is_active();
        self.set_active(next);
        next
    }

    pub fn render_html(&self) -> String {
        let checked = if self.active { " checked" } else { "" };
        format!(
            "<label class=\"halal-switch\"><input type=\"checkbox\" role=\"switch\" aria-checked=\"{}\"{}/><span>{}</span></label>",
            self.active, checked, self.label
        )
    }

    #[cfg(feature = "gtk-ui")]
    pub fn as_widget(&self) -> &Switch {
        &self.widget
    }
}
