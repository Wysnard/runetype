//! Every element key the app gives Rune, in one place.
//!
//! Rune finds an element by its string key: focus (`tx.focus_when_shown`), scrolling
//! (`tx.scroll_into_view`), measuring (`cx.layout_size`), anchoring a popup (`.anchored`), the
//! headless tooling's scripts, and the tests all name elements this way. A key typed wrong in
//! one of those places still compiles and fails only when it runs, so every key is a constant
//! or a small function here and nothing spells one out by hand.
//!
//! The values are part of how the app is tested and must not change lightly: the test suites
//! in `crates/app/tests` use these names, and two things outside the Rust code spell keys as
//! plain strings and are not checked by the compiler. `crates/app/scripts/session.json` is
//! a script the headless tooling plays, and `scripts/snapshots.sh` greps a rendered tree for
//! `"result-wpm"` ([`RESULT_WPM`]) to check the session reached the results screen. Renaming
//! a key means updating those by hand too.

// The page and what is on every screen.

/// The whole window, under the page.
pub const ROOT: &str = "root";
/// The page: the header, the current screen and the footer. Its size is the window's.
pub const PAGE: &str = "page";
/// The current screen's main area, between the header and the footer. Each screen measures
/// it to size its contents.
pub const STAGE: &str = "stage";
/// The bar across the top of the page.
pub const TOP: &str = "top";
/// The menu of icon buttons in the top bar.
pub const HEADER: &str = "header";
/// The logo, top left, which opens a fresh practice test.
pub const LOGO: &str = "logo";
/// The menu button that opens the typing screen.
pub const NAV_TEST: &str = "nav-test";
/// The menu button that opens the stats screen.
pub const NAV_STATS: &str = "nav-stats";
/// The menu button that opens the settings screen.
pub const NAV_SETTINGS: &str = "nav-settings";
/// The stats screen's title in the top bar.
pub const TITLE_STATS: &str = "title-stats";
/// The settings screen's title in the top bar.
pub const TITLE_SETTINGS: &str = "title-settings";
/// The line of shortcut hints along the bottom.
pub const FOOTER: &str = "footer";
/// The footer's link to the source code on GitHub.
pub const FOOTER_GITHUB: &str = "footer-github";
/// The footer's link that writes an email to the author.
pub const FOOTER_MAIL: &str = "footer-mail";
/// A short message in the footer ("Copied", an error).
pub const NOTICE: &str = "notice";
/// The label under a hovered or focused icon button.
pub const TOOLTIP: &str = "tooltip";
/// The text of [`TOOLTIP`].
pub const TOOLTIP_TEXT: &str = "tooltip-text";
/// The label over the chart bar under the pointer.
pub const BAR_TOOLTIP: &str = "bar-tooltip";
/// The strong first line of [`BAR_TOOLTIP`].
pub const BAR_TOOLTIP_TITLE: &str = "bar-tooltip-title";
/// The quiet second line of [`BAR_TOOLTIP`].
pub const BAR_TOOLTIP_DETAIL: &str = "bar-tooltip-detail";

// Shared controls (`ui::Look`).

/// The drawing inside an icon button while it is at rest.
pub fn icon(button: &str) -> String {
    format!("{button}-icon")
}

/// The drawing inside an icon button while its move plays. Each play is a new element, so
/// the count is part of the key.
pub fn icon_playing(button: &str, plays: u32) -> String {
    format!("{button}-icon-{plays}")
}

/// The pill behind the selected chip of a group of choices. It flies from chip to chip, so
/// there is one per group.
pub fn selected(group: &str) -> String {
    format!("{group}-selected")
}

/// The accent line that slides under a text link on hover or focus.
pub const ACCENT_LINE: &str = "accent-line";

// The typing screen.

/// The typing screen's column.
pub const TYPING: &str = "typing";
/// The label over the passage that warns that Caps Lock is on.
pub const CAPS_WARNING: &str = "caps-warning";
/// The pill of test options and modes over the passage.
pub const MODE_BAR: &str = "mode-bar";
/// The punctuation toggle in the mode bar.
pub const OPT_PUNCTUATION: &str = "opt-punctuation";
/// The capitals toggle in the mode bar.
pub const OPT_CAPITALS: &str = "opt-capitals";
/// The numbers toggle in the mode bar.
pub const OPT_NUMBERS: &str = "opt-numbers";
/// The group of mode choices (time, words, quote, zen, custom), for [`selected`].
pub const MODE_GROUP: &str = "mode";
/// The line under the passage naming a quote's source (empty in other modes).
pub const QUOTE_SOURCE: &str = "quote-source";
/// The slot in the mode bar holding the current mode's own choices.
pub const PARAMS: &str = "params";
/// The group of a mode's own choices (seconds, word counts, quote lengths), for [`selected`].
pub const PARAM_GROUP: &str = "param";

/// A mode's chip in the mode bar: `mode` is its family's name ("time", "words", …).
pub fn mode(family: &str) -> String {
    format!("mode-{family}")
}

/// A time test's length in seconds, in the mode bar.
pub fn time(secs: impl std::fmt::Display) -> String {
    format!("time-{secs}")
}

/// A words test's count, in the mode bar.
pub fn words(count: impl std::fmt::Display) -> String {
    format!("words-{count}")
}

/// The chip after a mode's lengths that opens the custom-length dialog: `family` is "time"
/// or "words".
pub fn custom_amount(family: &str) -> String {
    format!("{family}-custom")
}

/// A quote length, by its label, in the mode bar.
pub fn quote(length: &str) -> String {
    format!("quote-{length}")
}

/// The chip in the mode bar that opens the custom text dialog.
pub const CUSTOM_EDIT: &str = "custom-edit";
/// The pill shown in place of the mode bar while a replay runs.
pub const REPLAY_BAR: &str = "replay-bar";

/// A replay speed's chip, by the speed as a whole number ("replay-2x").
pub fn replay_speed(speed: f64) -> String {
    format!("replay-{speed:.0}x")
}

/// The icon button that leaves a replay.
pub const REPLAY_STOP: &str = "replay-stop";
/// The restart icon button under the passage.
pub const RESET: &str = "reset";
/// The live numbers while a test runs: the timer and, if shown, the speed.
pub const LIVE: &str = "live";
/// The countdown (or count) of the running test.
pub const TIMER: &str = "timer";
/// The words under the poster counter that say what its number counts.
pub const TIMER_MEANING: &str = "timer-meaning";
/// The live words a minute.
pub const LIVE_WPM: &str = "live-wpm";
/// The layer that holds the poster or corner counter over the page.
pub const COUNTER: &str = "counter";
/// The live speed and its caption in the poster counter.
pub const LIVE_SPEED: &str = "live-speed";
/// The progress bar along the top of the page.
pub const TIME_LINE: &str = "time-line";
/// The passage: every word, positioned in lines. The caret is measured against it.
pub const WORDS: &str = "words";
/// The window over [`WORDS`] that clips it to the lines shown.
pub const LINES: &str = "lines";
/// The caret.
pub const CARET: &str = "caret";
/// The glow behind the typed text.
pub const TRAIL: &str = "trail";
/// The window that clips [`TRAIL`] to the typed part of the line.
pub const TRAIL_WINDOW: &str = "trail-window";
/// The pace ghost: a faint second caret at the best speed.
pub const GHOST: &str = "ghost";
/// The theme's background behind the page.
pub const SURFACE: &str = "surface";
/// The moving gradient of a gradient background.
pub const MESH: &str = "mesh";

/// A word of the passage, by its index.
pub fn word(index: usize) -> String {
    format!("w{index}")
}

/// A letter of the passage: word `word`, letter `letter` within it.
pub fn letter(word: usize, letter: usize) -> String {
    format!("{word}:{letter}")
}

/// A line of the passage, by its index.
pub fn line(index: usize) -> String {
    format!("l{index}")
}

// The on-screen keyboard.

/// The on-screen keyboard (and the stats screen's heatmap, which is the same keyboard).
pub const KEYBOARD: &str = "keyboard";
/// The line under the heatmap about the key being inspected.
pub const KEY_INSPECTION: &str = "key-inspection";

/// The name a key goes by in other keys: the character itself, or "space".
fn key_name(ch: char) -> String {
    if ch == ' ' { "space".to_owned() } else { ch.to_string() }
}

/// A key of the on-screen keyboard.
pub fn key_cap(ch: char) -> String {
    format!("key-{}", key_name(ch))
}

/// The moulded plastic surface of a key, for plastic keycaps.
pub fn plastic(ch: char) -> String {
    format!("plastic-{}", key_name(ch))
}

// The results screen.

/// The results screen's column.
pub const RESULTS: &str = "results";
/// The first column of the results: the speed and what goes with it.
pub const HEADLINES: &str = "headlines";
/// The words a minute of the result.
pub const RESULT_WPM: &str = "result-wpm";
/// The accuracy of the result.
pub const RESULT_ACC: &str = "result-acc";
/// The consistency of the result.
pub const RESULT_CONSISTENCY: &str = "result-consistency";
/// The number of mistakes in the result.
pub const RESULT_MISTAKES: &str = "result-mistakes";
/// The row of numbers beside the speed.
pub const NUMBERS: &str = "numbers";
/// The line of notes under the chart.
pub const RESULT_NOTE: &str = "result-note";
/// The quiet line about the best for this test.
pub const PB_LINE: &str = "pb-line";
/// The line that says a result is a new best.
pub const PB_BADGE: &str = "pb-badge";
/// The underline drawn under a new best.
pub const PB_UNDERLINE: &str = "pb-underline";
/// The sparks around a new best.
pub const PB_SPARKLES: &str = "pb-sparkles";
/// The row of action buttons under the result.
pub const ACTIONS: &str = "actions";
/// The icon button that starts the next test.
pub const NEXT_TEST: &str = "next-test";
/// The icon button that repeats the test just taken.
pub const REPEAT_TEST: &str = "repeat-test";
/// The icon button that practises the slowest words.
pub const PRACTISE_SLOW: &str = "practise-slow";
/// The icon button that plays the replay.
pub const WATCH_REPLAY: &str = "watch-replay";
/// The icon button that exports the replay as a video.
pub const EXPORT_VIDEO: &str = "export-video";

/// One of the sparkles of a new best, by its index.
pub fn spark(index: usize) -> String {
    format!("spark{index}")
}

// Charts.

/// The results screen's word chart.
pub const WORD_CHART: &str = "chart";
/// The word chart's baseline.
pub const CHART_BASE: &str = "chart-base";
/// The word chart's dashed average line.
pub const CHART_AVERAGE: &str = "chart-average";
/// The label of [`CHART_AVERAGE`].
pub const CHART_AVERAGE_LABEL: &str = "chart-average-label";

/// A bar of the word chart, by the word's index.
pub fn word_bar(index: usize) -> String {
    format!("bar{index}")
}

/// The invisible column over a word chart bar that answers the pointer, and anchors its label.
pub fn word_bar_hover(index: usize) -> String {
    format!("bar-hover{index}")
}

/// The label under a word chart bar worth a look.
pub fn word_bar_label(index: usize) -> String {
    format!("bar-label{index}")
}

/// A bar of a trend chart (`chart` is [`TREND_WPM`] or [`TREND_ACC`]).
pub fn trend_bar(chart: &str, index: usize) -> String {
    format!("{chart}-bar{index}")
}

/// The invisible column over a trend chart bar that answers the pointer, and anchors its label.
pub fn trend_hover(chart: &str, index: usize) -> String {
    format!("{chart}-hover{index}")
}

// The stats screen.

/// The stats screen's scrolling page.
pub const STATS: &str = "stats";
/// What the stats screen shows before there is any history.
pub const STATS_EMPTY: &str = "stats-empty";
/// The stats screen's column inside its scroll.
pub const STATS_BODY: &str = "stats-body";
/// The row of totals at the top.
pub const SUMMARY: &str = "summary";
/// The number of tests taken.
pub const SUM_TESTS: &str = "sum-tests";
/// The time spent typing.
pub const SUM_TIME: &str = "sum-time";
/// The fastest result.
pub const SUM_BEST: &str = "sum-best";
/// The average of the last ten results.
pub const SUM_RECENT: &str = "sum-recent";
/// The average accuracy.
pub const SUM_ACC: &str = "sum-acc";
/// The grid of bests, one per kind of test.
pub const BESTS: &str = "bests";

/// A best in the grid of bests, by the kind of test it is the best for (`Record::pb_key`).
pub fn best(pb_key: &str) -> String {
    format!("best-{pb_key}")
}

/// The row of trend charts.
pub const TRENDS: &str = "trends";
/// The trend chart of speed.
pub const TREND_WPM: &str = "trend-wpm";
/// The trend chart of accuracy.
pub const TREND_ACC: &str = "trend-acc";
/// The heatmap and the weak keys beside it.
pub const HEATMAP: &str = "heatmap";
/// The weakest keys, or the line saying there are none yet.
pub const WEAK_KEYS: &str = "weak-keys";
/// The link that practises the weak keys.
pub const PRACTISE_KEYS: &str = "practise-keys";
/// The box holding the history table.
pub const HISTORY: &str = "history";
/// The history table itself; its rows and cells take keys under this one.
pub const HISTORY_TABLE: &str = "history-table";

// The settings screen.

/// The settings screen's page.
pub const SETTINGS: &str = "settings";
/// The scrolling part of the settings, under the search.
pub const SETTINGS_SCROLL: &str = "settings-scroll";
/// The column of settings inside the scroll.
pub const SETTINGS_BODY: &str = "settings-body";
/// The line shown when no setting matches the search.
pub const SETTINGS_NONE: &str = "settings-none";
/// The box around the settings search.
pub const SETTINGS_SEARCH_BOX: &str = "settings-search-box";
/// The settings search field.
pub const SETTINGS_SEARCH: &str = "settings-search";
/// The chip that clears the settings search.
pub const SETTINGS_SEARCH_CLEAR: &str = "settings-search-clear";

/// A setting's row, by the setting's id ("theme", "word-list", …).
pub fn setting(id: &str) -> String {
    format!("set-{id}")
}

/// One option of a row of choices: the group's name, then the option's label ("motion-off").
pub fn option(group: &str, label: &str) -> String {
    format!("{group}-{label}")
}

/// A word list's chip, by the list's name.
pub fn word_list(name: &str) -> String {
    format!("list-{name}")
}

/// The grid of theme swatches.
pub const THEMES: &str = "themes";

/// A theme's swatch, by the theme's id.
pub fn theme(id: &str) -> String {
    format!("theme-{id}")
}

/// The × on the user's own theme's swatch that removes it.
pub fn theme_remove(id: &str) -> String {
    format!("theme-remove-{id}")
}

/// The name field that takes a swatch's label while the user's theme is renamed.
pub const THEME_RENAME: &str = "theme-rename";
/// The chip that opens the theme import dialog.
pub const THEME_IMPORT: &str = "theme-import";
/// The chip that copies the theme as JSON.
pub const THEME_COPY: &str = "theme-copy";
/// The row of the theme's colour swatches.
pub const COLOURS: &str = "colours";

/// A colour's swatch, by the colour slot's label ("bg", "text", …).
pub fn colour(slot: &str) -> String {
    format!("color-{slot}")
}

/// The picker for the colour being edited.
pub const COLOR_PICKER: &str = "color-picker";
/// The bands of font chips.
pub const FONTS: &str = "fonts";
/// The chip that opens the palette on the system's fonts.
pub const FONT_MORE: &str = "font-more";

/// A font's chip, by the font's name.
pub fn font(name: &str) -> String {
    format!("font-{name}")
}

/// The chip that makes the passage smaller.
pub const FONT_SMALLER: &str = "font-smaller";
/// The passage size between [`FONT_SMALLER`] and [`FONT_LARGER`].
pub const FONT_SIZE: &str = "font-size";
/// The chip that makes the passage larger.
pub const FONT_LARGER: &str = "font-larger";
/// The chip that clears the history.
pub const CLEAR_HISTORY: &str = "clear-history";
/// The chip that puts every setting back to its default.
pub const RESET_SETTINGS: &str = "reset-settings";

// Dialogs.

/// The dimmed layer behind a dialog or the palette.
pub const SCRIM: &str = "scrim";

/// A dialog's close button, by the dialog's key.
pub fn dialog_close(dialog: &str) -> String {
    format!("{dialog}-close")
}

/// The dialog for the user's own text.
pub const CUSTOM_TEXT_DIALOG: &str = "custom-text-dialog";
/// The text field of [`CUSTOM_TEXT_DIALOG`].
pub const CUSTOM_TEXT_INPUT: &str = "custom-text-input";
/// The word count under the custom text.
pub const CUSTOM_COUNT: &str = "custom-count";
/// The button that uses the custom text.
pub const CUSTOM_SAVE: &str = "custom-save";
/// The dialog for a time limit or word count of the user's own.
pub const AMOUNT_DIALOG: &str = "amount-dialog";
/// The field of [`AMOUNT_DIALOG`].
pub const AMOUNT_INPUT: &str = "amount-input";
/// What was wrong with the length typed in.
pub const AMOUNT_ERROR: &str = "amount-error";
/// The button that uses the length.
pub const AMOUNT_SAVE: &str = "amount-save";
/// The dialog for importing a theme.
pub const THEME_IMPORT_DIALOG: &str = "theme-import-dialog";
/// The text field of [`THEME_IMPORT_DIALOG`].
pub const THEME_IMPORT_INPUT: &str = "theme-import-input";
/// What was wrong with the theme pasted in.
pub const THEME_IMPORT_ERROR: &str = "theme-import-error";
/// The button that adds the imported theme.
pub const IMPORT_SAVE: &str = "import-save";

// The command palette.

/// The command palette's panel.
pub const PALETTE: &str = "palette";
/// The palette's search field.
pub const PALETTE_INPUT: &str = "palette-input";
/// The palette's list of commands.
pub const PALETTE_LIST: &str = "palette-list";

/// A command in the palette, by its label.
pub fn command(label: &str) -> String {
    format!("cmd-{label}")
}
