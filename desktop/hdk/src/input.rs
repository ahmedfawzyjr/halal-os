//! Halal Design Kit (HDK) - Input Field Component (pure-Rust core + optional GTK4 binding).

#[cfg(feature = "gtk-ui")]
use gtk4::prelude::*;
#[cfg(feature = "gtk-ui")]
use gtk4::Entry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputType {
    Text,
    Password,
    Search,
}

impl InputType {
    pub fn as_html_type(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Password => "password",
            Self::Search => "search",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputState {
    Default,
    Success,
    Error,
    Warning,
}

pub struct HalalInput {
    placeholder: String,
    input_type: InputType,
    value: String,
    state: InputState,
    #[cfg(feature = "gtk-ui")]
    widget: Entry,
}

impl HalalInput {
    pub fn new(placeholder: &str, input_type: InputType) -> Self {
        #[cfg(feature = "gtk-ui")]
        let widget = {
            let entry = Entry::builder()
                .placeholder_text(placeholder)
                .css_classes(vec!["halal-input".to_string()])
                .build();
            if input_type == InputType::Password {
                entry.set_visibility(false);
            }
            entry
        };
        Self {
            placeholder: placeholder.to_string(),
            input_type,
            value: String::new(),
            state: InputState::Default,
            #[cfg(feature = "gtk-ui")]
            widget,
        }
    }

    pub fn text(&self) -> String {
        #[cfg(feature = "gtk-ui")]
        {
            self.widget.text().to_string()
        }
        #[cfg(not(feature = "gtk-ui"))]
        {
            self.value.clone()
        }
    }

    pub fn set_text(&mut self, text: &str) {
        self.value = text.to_string();
        #[cfg(feature = "gtk-ui")]
        self.widget.set_text(text);
    }

    pub fn state(&self) -> InputState {
        self.state
    }

    pub fn set_state(&mut self, state: &str) {
        self.state = match state {
            "success" => InputState::Success,
            "error" => InputState::Error,
            "warning" => InputState::Warning,
            _ => InputState::Default,
        };
        #[cfg(feature = "gtk-ui")]
        {
            self.widget.remove_css_class("success");
            self.widget.remove_css_class("error");
            self.widget.remove_css_class("warning");
            if self.state != InputState::Default {
                self.widget.add_css_class(state);
            }
        }
    }

    pub fn render_html(&self) -> String {
        let state_cls = match self.state {
            InputState::Success => " success",
            InputState::Error => " error",
            InputState::Warning => " warning",
            InputState::Default => "",
        };
        let aria_invalid = if self.state == InputState::Error {
            " aria-invalid=\"true\""
        } else {
            ""
        };
        format!(
            "<input type=\"{}\" class=\"halal-input{}\" placeholder=\"{}\" value=\"{}\"{} />",
            self.input_type.as_html_type(),
            state_cls,
            escape_attr(&self.placeholder),
            escape_attr(&self.value),
            aria_invalid
        )
    }

    #[cfg(feature = "gtk-ui")]
    pub fn as_widget(&self) -> &Entry {
        &self.widget
    }
}

fn escape_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
