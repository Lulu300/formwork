//! The text of the page: escaping it and recording the characters each face shows, so that
//! the fonts are reduced to them.

use formwork_docx::theme::look::Role;

use super::{Face, REGULAR, Writer, escape};

/// The character of an XML character reference such as `#x2212` or `lt`, without `&`
/// and `;`.
fn decode_reference(name: &str) -> Option<char> {
    let number = match name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => name
            .strip_prefix('#')
            .and_then(|decimal| decimal.parse().ok()),
    };
    if let Some(number) = number {
        return char::from_u32(number);
    }
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => None,
    }
}

impl<'a> Writer<'a> {
    /// Runs `write` with the text set in a face, then comes back to the current one.
    pub(super) fn in_face<T>(
        &mut self,
        role: Role,
        weight: u16,
        italic: bool,
        write: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let outer = self.face;
        self.face = Face {
            role,
            weight,
            italic,
        };
        let written = write(self);
        self.face = outer;
        written
    }

    /// Escapes text shown in the current face, and records its characters.
    pub(super) fn text(&mut self, text: &str) -> String {
        let face = self.face;
        self.record(face.role, face.weight, face.italic, text);
        escape(text)
    }

    /// Records the characters `text` shows in a face.
    pub(super) fn record(&mut self, role: Role, weight: u16, italic: bool, text: &str) {
        let face = Face {
            role,
            weight,
            italic,
        };
        let chars = self.chars.entry(face).or_default();
        chars.extend(text.chars());
        if self.capitals {
            chars.extend(text.to_uppercase().chars());
        }
    }

    /// Records the characters a formula's MathML shows: its text, its references decoded,
    /// and the radical sign a root draws from the font.
    pub(super) fn record_math(&mut self, mathml: &str) {
        let mut shown = String::new();
        if mathml.contains("<msqrt") || mathml.contains("<mroot") {
            shown.push('√');
        }
        let mut in_tag = false;
        let mut reference: Option<String> = None;
        for c in mathml.chars() {
            match (c, &mut reference) {
                ('<', None) => in_tag = true,
                ('>', None) => in_tag = false,
                (_, None) if in_tag => {}
                ('&', None) => reference = Some(String::new()),
                (';', Some(name)) => {
                    shown.extend(decode_reference(name));
                    reference = None;
                }
                (c, Some(name)) => name.push(c),
                (c, None) => shown.push(c),
            }
        }
        self.record(Role::Math, REGULAR, false, &shown);
    }
}
