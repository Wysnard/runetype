//! Links: what the address bar says about the app, and the other way round.
//!
//! A link names a screen and, on the typing screen, the test setup, as a query string:
//!
//! ```text
//! ?mode=time-30&list=english_200            a 30 second test
//! ?mode=words-50&list=english_1k&punct=1&caps=1    fifty words of prose: punctuation and capitals
//! ?mode=quote-short                         a short quote
//! ?screen=stats                             the stats screen
//! ?screen=settings&q=caret                   the settings, searched for "caret"
//! ```
//!
//! It is a query, not a path or a hash, so a static host (GitHub Pages) serves every link
//! from the same page. Everything here is plain data, so it runs, and is tested, on the
//! desktop too; only reading and writing the browser's address bar is wasm
//! ([`crate::platform`]).
//!
//! Links come from outside, so reading one never fails: what isn't understood is ignored.
//! A link carries the kind of test, never its words, and never the theme or other looks.

use typhra_core::{Mode, QuoteLen, Settings};

use crate::state::Screen;

/// The longest settings search a link keeps, in characters: a search is a few words, and an
/// address can't grow without end. The search field itself stops there too.
pub const MAX_SEARCH: usize = 100;

/// How a test is set up: what a link on the typing screen holds. The word list and the
/// decorations belong to time and words tests only; for the other modes they are `None`. In a
/// link read from outside, `None` also means "not said": that setting is left as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestSetup {
    pub mode: Mode,
    pub list: Option<String>,
    pub punctuation: Option<bool>,
    pub capitals: Option<bool>,
    pub numbers: Option<bool>,
}

impl TestSetup {
    /// The setup these settings ask for.
    pub fn of(x: &Settings) -> TestSetup {
        let words = has_words(x.mode);
        TestSetup {
            mode: x.mode,
            list: words.then(|| x.word_list.clone()),
            punctuation: words.then_some(x.punctuation),
            capitals: words.then_some(x.capitals),
            numbers: words.then_some(x.numbers),
        }
    }

    /// Whether this is [`TestSetup::of`] these settings, without building one.
    fn is_of(&self, x: &Settings) -> bool {
        let words = has_words(x.mode);
        self.mode == x.mode
            && self.list.as_deref() == words.then_some(x.word_list.as_str())
            && self.punctuation == words.then_some(x.punctuation)
            && self.capitals == words.then_some(x.capitals)
            && self.numbers == words.then_some(x.numbers)
    }
}

/// Whether tests in this mode draw from a word list, with punctuation, capitals and numbers.
fn has_words(mode: Mode) -> bool {
    matches!(mode, Mode::Time(_) | Mode::Words(_))
}

/// A search as a link keeps it: trimmed, and at most [`MAX_SEARCH`] characters.
pub fn clip_search(search: &str) -> &str {
    let search = search.trim();
    let end = search.char_indices().nth(MAX_SEARCH).map_or(search.len(), |(i, _)| i);
    search[..end].trim_end()
}

/// A place in the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// Never `Results`: a result isn't something to link to, so it counts as the typing
    /// screen it came from.
    pub screen: Screen,
    /// Only on the typing screen, and only when the link says. A bare address is `None`: it
    /// leaves the test as it was.
    pub test: Option<TestSetup>,
    /// What the settings screen is searched for; empty elsewhere.
    pub search: String,
}

impl Link {
    /// The link of `screen` shown with these settings, the settings screen searched for `search`.
    pub fn of(screen: Screen, x: &Settings, search: &str) -> Link {
        match screen {
            Screen::Typing | Screen::Results => Link { screen: Screen::Typing, test: Some(TestSetup::of(x)), search: String::new() },
            Screen::Settings => Link { screen, test: None, search: clip_search(search).to_owned() },
            Screen::Stats => Link { screen, test: None, search: String::new() },
        }
    }

    /// Whether this is [`Link::of`] the same things, without building one: the app asks every
    /// frame, and nearly always the answer is yes.
    pub fn is_of(&self, screen: Screen, x: &Settings, search: &str) -> bool {
        match screen {
            Screen::Typing | Screen::Results => {
                self.screen == Screen::Typing && self.test.as_ref().is_some_and(|t| t.is_of(x)) && self.search.is_empty()
            }
            Screen::Settings => self.screen == screen && self.test.is_none() && self.search == clip_search(search),
            Screen::Stats => self.screen == screen && self.test.is_none() && self.search.is_empty(),
        }
    }

    /// A bare address: the typing screen, the test left as it was.
    pub fn bare() -> Link {
        Link { screen: Screen::Typing, test: None, search: String::new() }
    }

    /// Reads a query string, with or without its `?`. Anything unknown is left out, and a test
    /// setting the link doesn't mention is `None`.
    pub fn parse(query: &str) -> Link {
        let pairs = pairs(query);
        let get = |name: &str| pairs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        let flag = |name: &str| match get(name) {
            Some("1") => Some(true),
            Some("0") => Some(false),
            _ => None,
        };
        let screen = match get("screen") {
            Some("stats") => Screen::Stats,
            Some("settings") => Screen::Settings,
            _ => Screen::Typing,
        };
        let test = match (screen, get("mode").and_then(parse_mode)) {
            (Screen::Typing, Some(mode)) if has_words(mode) => Some(TestSetup {
                mode,
                list: get("list").map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned),
                punctuation: flag("punct"),
                // A link from before capitals were their own choice had them with punctuation.
                capitals: flag("caps").or(flag("punct")),
                numbers: flag("numbers"),
            }),
            (Screen::Typing, Some(mode)) => Some(TestSetup { mode, list: None, punctuation: None, capitals: None, numbers: None }),
            _ => None,
        };
        let search = match screen {
            Screen::Settings => get("q").map(|q| clip_search(q).to_owned()).unwrap_or_default(),
            _ => String::new(),
        };
        Link { screen, test, search }
    }

    /// The query string for this link, with its `?` (empty for a bare address).
    pub fn query(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        match self.screen {
            Screen::Stats => parts.push("screen=stats".to_owned()),
            Screen::Settings => {
                parts.push("screen=settings".to_owned());
                if !self.search.is_empty() {
                    parts.push(format!("q={}", encode(&self.search)));
                }
            }
            Screen::Typing | Screen::Results => {}
        }
        if let (Screen::Typing, Some(test)) = (self.screen, &self.test) {
            parts.push(format!("mode={}", test.mode.key()));
            if let Some(list) = &test.list {
                parts.push(format!("list={}", encode(list)));
            }
            // Written whether on or off, so a shared link sets the test up the same for everyone.
            for (name, value) in [("punct", test.punctuation), ("caps", test.capitals), ("numbers", test.numbers)] {
                if let Some(on) = value {
                    parts.push(format!("{name}={}", u8::from(on)));
                }
            }
        }
        if parts.is_empty() { String::new() } else { format!("?{}", parts.join("&")) }
    }
}

/// `time-30`, `words-25`, `quote-short`, `zen`, `custom`: [`Mode::key`], read back.
fn parse_mode(text: &str) -> Option<Mode> {
    match text.split_once('-') {
        None => match text {
            "zen" => Some(Mode::Zen),
            "custom" => Some(Mode::Custom),
            _ => None,
        },
        Some(("time", n)) => n.parse().ok().filter(|n| *n > 0).map(Mode::Time),
        Some(("words", n)) => n.parse().ok().filter(|n| *n > 0).map(Mode::Words),
        Some(("quote", len)) => QuoteLen::ALL.into_iter().find(|l| l.label() == len).map(Mode::Quote),
        Some(_) => None,
    }
}

/// The `name=value` pairs of a query string, decoded.
fn pairs(query: &str) -> Vec<(String, String)> {
    query
        .trim_start_matches('?')
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(name), decode(value))
        })
        .collect()
}

/// Percent-encodes everything but letters, digits and `-_.~`.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Reads percent-escapes and `+` as a space; a stray `%` stays as it is.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let escaped = (bytes[i] == b'%')
            .then(|| bytes.get(i + 1..i + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (escaped, bytes[i]) {
            (Some(byte), _) => {
                out.push(byte);
                i += 3;
            }
            (None, b'+') => {
                out.push(b' ');
                i += 1;
            }
            (None, byte) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(mode: Mode) -> Settings {
        let mut x = Settings { word_list: "english_1k".into(), punctuation: true, capitals: false, numbers: false, ..Settings::default() };
        x.set_mode(mode);
        x
    }

    fn typing(mode: Mode) -> Link {
        Link::of(Screen::Typing, &settings(mode), "")
    }

    #[test]
    fn a_test_round_trips_through_its_query() {
        for mode in [Mode::Time(30), Mode::Words(50), Mode::Quote(QuoteLen::Long), Mode::Zen, Mode::Custom] {
            let link = typing(mode);
            assert_eq!(Link::parse(&link.query()), link, "{}", link.query());
        }
        assert_eq!(typing(Mode::Words(50)).query(), "?mode=words-50&list=english_1k&punct=1&caps=0&numbers=0");
    }

    #[test]
    fn only_a_timed_or_words_test_names_a_list() {
        assert_eq!(typing(Mode::Quote(QuoteLen::Short)).query(), "?mode=quote-short");
        assert_eq!(typing(Mode::Zen).query(), "?mode=zen");
        // So the setup of a quote is the same link whatever the (unused) list or decorations.
        let mut x = settings(Mode::Zen);
        x.punctuation = false;
        x.word_list = "english_200".into();
        assert_eq!(Link::of(Screen::Typing, &x, ""), typing(Mode::Zen));
        assert_eq!(Link::parse("?mode=zen&list=english_1k&punct=1").test.unwrap().punctuation, None);
    }

    #[test]
    fn other_screens_carry_no_test() {
        let x = settings(Mode::Time(30));
        assert_eq!(Link::of(Screen::Stats, &x, "caret").query(), "?screen=stats");
        assert_eq!(Link::of(Screen::Settings, &x, "").query(), "?screen=settings");
        assert_eq!(Link::parse("?screen=stats&mode=time-30&q=caret"), Link { screen: Screen::Stats, test: None, search: String::new() });
    }

    #[test]
    fn a_result_is_the_typing_screen_it_came_from() {
        let x = settings(Mode::Time(15));
        assert_eq!(Link::of(Screen::Results, &x, ""), Link::of(Screen::Typing, &x, ""));
    }

    #[test]
    fn a_bare_address_changes_nothing() {
        for query in ["", "?", "?utm_source=x", "?screen=results", "?mode=", "?mode=sprint-9", "?mode=time-0", "?mode=time-x"] {
            assert_eq!(Link::parse(query), Link::bare(), "{query:?}");
        }
    }

    #[test]
    fn what_a_link_does_not_say_is_left_alone() {
        let test = Link::parse("mode=time-60").test.unwrap();
        assert_eq!(test, TestSetup { mode: Mode::Time(60), list: None, punctuation: None, capitals: None, numbers: None });
        let test = Link::parse("?mode=time-15&numbers=1&punct=0&caps=1&list=").test.unwrap();
        assert_eq!((test.list, test.punctuation, test.capitals, test.numbers), (None, Some(false), Some(true), Some(true)));
        assert_eq!(Link::parse("?mode=time-15&punct=yes").test.unwrap().punctuation, None);
    }

    #[test]
    fn an_older_link_with_punctuation_brings_capitals_too() {
        let test = Link::parse("?mode=time-30&punct=1").test.unwrap();
        assert_eq!((test.punctuation, test.capitals), (Some(true), Some(true)));
        let test = Link::parse("?mode=time-30&punct=1&caps=0").test.unwrap();
        assert_eq!((test.punctuation, test.capitals), (Some(true), Some(false)));
    }

    #[test]
    fn a_list_name_with_odd_characters_survives() {
        let x = Settings { word_list: "my list & more/é".into(), ..settings(Mode::Time(30)) };
        let link = Link::of(Screen::Typing, &x, "");
        let query = link.query();
        assert!(query.is_ascii() && !query.contains(' ') && !query.contains("& "), "{query}");
        assert_eq!(Link::parse(&query), link);
    }

    #[test]
    fn the_settings_search_rides_along() {
        let x = settings(Mode::Time(30));
        let link = Link::of(Screen::Settings, &x, "  key sound ");
        assert_eq!(link.query(), "?screen=settings&q=key%20sound");
        assert_eq!(Link::parse(&link.query()), link);
        assert_eq!(Link::parse("?screen=settings&q=key+sound").search, "key sound");
        assert_eq!(Link::parse("?q=caret").search, "", "only the settings screen is searched");
        let long = "é".repeat(500);
        assert_eq!(Link::parse(&format!("?screen=settings&q={long}")).search.chars().count(), MAX_SEARCH);
        // Written and read back, a long search is cut the same way both times.
        let link = Link::of(Screen::Settings, &x, &long);
        assert_eq!(Link::parse(&link.query()), link);
    }

    #[test]
    fn is_of_agrees_with_of() {
        let screens = [Screen::Typing, Screen::Results, Screen::Stats, Screen::Settings];
        let mut setups = Vec::new();
        for mode in [Mode::Time(30), Mode::Time(60), Mode::Words(25), Mode::Quote(QuoteLen::Short), Mode::Zen] {
            for (list, punctuation, capitals, numbers) in [
                ("english_1k", true, true, false),
                ("english_200", true, true, false),
                ("english_1k", false, false, false),
                ("english_1k", true, false, true),
                ("english_1k", false, true, false),
            ] {
                let mut x = Settings { word_list: list.into(), punctuation, capitals, numbers, ..Settings::default() };
                x.set_mode(mode);
                setups.push(x);
            }
        }
        let searches = ["", "caret", " caret ", "sound"];
        let mut links = Vec::new();
        for screen in screens {
            for x in &setups {
                for search in searches {
                    links.push(Link::of(screen, x, search));
                }
            }
        }
        for link in &links {
            for screen in screens {
                for x in &setups {
                    for search in searches {
                        assert_eq!(link.is_of(screen, x, search), *link == Link::of(screen, x, search));
                    }
                }
            }
        }
    }

    #[test]
    fn broken_escapes_do_not_panic() {
        for query in ["?list=%", "?list=%zz", "?list=%e9", "?mode=%ff%fe", "?%=%&&=&", "?mode=time-9999999999999"] {
            let _ = Link::parse(query);
        }
    }
}
