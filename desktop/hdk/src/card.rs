//! Halal Design Kit (HDK) - Card Surface Component (pure-Rust core + optional GTK4 binding).

#[cfg(feature = "gtk-ui")]
use gtk4::prelude::*;
#[cfg(feature = "gtk-ui")]
use gtk4::{Box as GtkBox, Orientation, Widget};

pub struct HalalCard {
    elevation: u32,
    glass: bool,
    children_html: Vec<String>,
    #[cfg(feature = "gtk-ui")]
    widget: GtkBox,
}

impl HalalCard {
    pub fn new(elevation: u32, glass: bool) -> Self {
        let clamped = elevation.clamp(0, 5);
        #[cfg(feature = "gtk-ui")]
        let widget = {
            let b = GtkBox::builder()
                .orientation(Orientation::Vertical)
                .css_classes(vec![
                    "halal-card".to_string(),
                    format!("elevation-{}", clamped),
                ])
                .build();
            if glass {
                b.add_css_class(if clamped > 1 {
                    "glass-panel-elevated"
                } else {
                    "glass-panel"
                });
            }
            b
        };
        Self {
            elevation: clamped,
            glass,
            children_html: Vec::new(),
            #[cfg(feature = "gtk-ui")]
            widget,
        }
    }

    pub fn elevation(&self) -> u32 {
        self.elevation
    }

    pub fn set_elevation(&mut self, elevation: u32) {
        #[cfg(feature = "gtk-ui")]
        self.widget
            .remove_css_class(&format!("elevation-{}", self.elevation));
        self.elevation = elevation.clamp(0, 5);
        #[cfg(feature = "gtk-ui")]
        self.widget
            .add_css_class(&format!("elevation-{}", self.elevation));
    }

    pub fn push_html(&mut self, fragment: impl Into<String>) {
        self.children_html.push(fragment.into());
    }

    pub fn render_html(&self) -> String {
        let glass_cls = if self.glass {
            if self.elevation > 1 {
                " glass-panel-elevated"
            } else {
                " glass-panel"
            }
        } else {
            ""
        };
        format!(
            "<div class=\"halal-card elevation-{}{}\" role=\"region\">{}</div>",
            self.elevation,
            glass_cls,
            self.children_html.join("")
        )
    }

    #[cfg(feature = "gtk-ui")]
    pub fn add<W: IsA<Widget>>(&self, child: &W) {
        self.widget.append(child);
    }

    #[cfg(feature = "gtk-ui")]
    pub fn as_widget(&self) -> &GtkBox {
        &self.widget
    }
}
