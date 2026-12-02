//! Dialogs: the custom-text editor, the custom-length field and the theme importer.

use rune::{El, TextEdit, Tx, col, el, row, spacer, text};
use rune_kit::TextArea;
use typhra_core::Mode;

use crate::keys;
use crate::state::{Amount, Overlay, State};
use crate::ui::Look;

/// Dims the page and holds `panel` centred horizontally, `top` points down.
pub fn scrim(look: &Look, panel: El, top: f32) -> El {
    col()
        .key(keys::SCRIM)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rune::Color::BLACK.alpha(if look.t.dark { 0.45 } else { 0.25 }))
        .items_center()
        .pt(top)
        .child(panel)
}

/// A dialog's panel: its title with a close button at the right, and a line of help.
fn dialog(s: &State, look: &Look, key: &str, title: &str, help: &str) -> El {
    let t = &look.t;
    let heading = row()
        .w_full()
        .center_y()
        .child(text(title).font(look.ui_strong(16.0)).color(t.text))
        .child(spacer())
        .child(look.icon_button(s, &keys::dialog_close(key), &crate::icons::CLOSE, "Close", t.sub, (32.0, 18.0)).on_press_tx(close));
    col()
        .key(key.to_owned())
        .role("dialog")
        .label(title)
        .w(620.0)
        .padding(20.0)
        .gap(12.0)
        .radius(12.0)
        .fill(t.raised())
        .border(1.0, t.line())
        .shadow(18.0, 48.0, rune::Color::BLACK.alpha(if t.dark { 0.5 } else { 0.18 }))
        .modal_tx(true, |s: &mut State, tx| close(s, tx))
        .child(heading)
        .child(text(help).font(look.ui(13.0)).color(t.sub).wrap())
}

fn close(s: &mut State, tx: &mut Tx) {
    s.overlay = Overlay::None;
    tx.blur();
}

pub fn open_custom_text(s: &mut State, tx: &mut Tx) {
    s.custom_edit = TextEdit::new(s.settings.custom_text.as_str());
    s.overlay = Overlay::CustomText;
    tx.focus_when_shown(keys::CUSTOM_TEXT_INPUT, false);
}

/// Opens the field for a time limit or word count of the user's own, holding the current one.
pub fn open_custom_amount(s: &mut State, tx: &mut Tx, amount: Amount) {
    let current = match amount {
        Amount::Time => s.settings.time,
        Amount::Words => s.settings.words,
    };
    s.amount_edit = TextEdit::new(current.to_string());
    s.amount_error = None;
    s.overlay = Overlay::CustomAmount(amount);
    tx.focus_when_shown(keys::AMOUNT_INPUT, false);
}

pub fn open_theme_import(s: &mut State, tx: &mut Tx) {
    s.import_edit = TextEdit::new("");
    s.import_error = None;
    s.overlay = Overlay::ThemeImport;
    tx.focus_when_shown(keys::THEME_IMPORT_INPUT, false);
}

/// Collapses pasted text to single spaces: line breaks and tabs are not typeable here.
pub fn normalise(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn save_custom_text(s: &mut State, tx: &mut Tx) {
    let text = normalise(&s.custom_edit.text);
    close(s, tx);
    s.update_settings(|x| {
        x.custom_text = text;
        x.set_mode(Mode::Custom);
    });
    // Saving the same text again is no settings change, but it should still start the test.
    if s.session.mode != Mode::Custom || s.session.phase != typhra_core::Phase::Idle {
        s.new_test();
    }
}

pub fn custom_text(s: &State, look: &Look) -> El {
    let words = s.custom_edit.text.split_whitespace().count();
    let area = TextArea::new(&s.custom_edit)
        .label("Custom text")
        .placeholder("Paste or type the text you want to practise…")
        .width(None)
        .rows(8)
        .max_height(260.0)
        .on_edit(|s: &mut State| &mut s.custom_edit)
        .build(&look.k)
        .key(keys::CUSTOM_TEXT_INPUT);
    let panel =
        dialog(s, look, keys::CUSTOM_TEXT_DIALOG, "custom text", "Type your own text. Line breaks become spaces.").child(area).child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text(format!("{words} words")).key(keys::CUSTOM_COUNT).font(look.ui(13.0)).color(look.t.sub))
                .child(spacer())
                .child(look.button(keys::CUSTOM_SAVE, "use this text", true).on_press_tx(save_custom_text)),
        );
    scrim(look, panel, 110.0)
}

fn save_custom_amount(s: &mut State, tx: &mut Tx) {
    let Overlay::CustomAmount(amount) = s.overlay else { return };
    let text = s.amount_edit.text.clone();
    match s.set_custom_amount(amount, &text) {
        Ok(()) => {
            s.amount_error = None;
            close(s, tx);
        }
        Err(error) => s.amount_error = Some(error),
    }
}

pub fn custom_amount(s: &State, look: &Look, amount: Amount) -> El {
    let (title, help, placeholder) = match amount {
        Amount::Time => ("custom time", "How long the test runs: seconds, or minutes such as 2m, 1m30s or 1:30.", "seconds"),
        Amount::Words => ("custom word count", "How many words the test has.", "words"),
    };
    let field = rune_kit::TextInput::new(&s.amount_edit)
        .label(title)
        .placeholder(placeholder)
        .width(None)
        .invalid(s.amount_error.is_some())
        .on_edit(|s: &mut State| &mut s.amount_edit)
        .on_change(|s: &mut State, _| s.amount_error = None)
        .on_submit(save_custom_amount)
        .build(&look.k)
        .key(keys::AMOUNT_INPUT);
    let mut panel = dialog(s, look, keys::AMOUNT_DIALOG, title, help).w(420.0).child(field);
    if let Some(error) = &s.amount_error {
        panel = panel.child(text(error.clone()).key(keys::AMOUNT_ERROR).role("alert").font(look.ui(13.0)).color(look.t.error).wrap());
    }
    let panel = panel.child(
        row()
            .w_full()
            .gap(8.0)
            .child(spacer())
            .child(look.button(keys::AMOUNT_SAVE, "use this length", true).on_press_tx(save_custom_amount)),
    );
    scrim(look, el().child(panel), 110.0)
}

fn import(s: &mut State, tx: &mut Tx) {
    let json = s.import_edit.text.clone();
    match s.import_theme(&json) {
        Ok(()) => {
            s.import_error = None;
            close(s, tx);
        }
        Err(error) => s.import_error = Some(error),
    }
}

const THEME_EXAMPLE: &str = r##"{ "name": "My theme", "dark": { "bg": "#101418", "text": "#e8eef4", "accent": "#5ad1b8" } }"##;

pub fn theme_import(s: &State, look: &Look) -> El {
    let t = &look.t;
    let area = TextArea::new(&s.import_edit)
        .label("Theme JSON")
        .placeholder(THEME_EXAMPLE)
        .width(None)
        .rows(8)
        .max_height(260.0)
        .invalid(s.import_error.is_some())
        .on_edit(|s: &mut State| &mut s.import_edit)
        .on_change(|s: &mut State, _| s.import_error = None)
        .build(&look.k)
        .key(keys::THEME_IMPORT_INPUT);
    let help = "Paste a theme as JSON: a name, and a \"dark\" or \"light\" section with bg, text and accent colours. \
                Optional: sub, error, error-extra, and an \"effects\" section naming its look, as the settings screen shows it: \
                { \"surface\": \"grain\", \"ignition\": \"glow\", \"error\": \"ember\", \"caret\": \"glow\", \"keycaps\": \"plastic\", \"celebration\": \"big\" }.";
    let mut panel = dialog(s, look, keys::THEME_IMPORT_DIALOG, "import a theme", help).child(area);
    if let Some(error) = &s.import_error {
        panel = panel.child(text(error.clone()).key(keys::THEME_IMPORT_ERROR).role("alert").font(look.ui(13.0)).color(t.error).wrap());
    }
    let panel =
        panel.child(row().w_full().gap(8.0).child(spacer()).child(look.button(keys::IMPORT_SAVE, "add theme", true).on_press_tx(import)));
    scrim(look, el().child(panel), 110.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_text_collapses_to_single_spaces() {
        assert_eq!(normalise("  one\ttwo\n\nthree   four \r\n"), "one two three four");
        assert_eq!(normalise(" \n "), "");
    }

    #[test]
    fn the_example_in_the_placeholder_is_a_valid_theme() {
        assert!(crate::theme::Theme::from_json(THEME_EXAMPLE).is_ok());
    }
}
