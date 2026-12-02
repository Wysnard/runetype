//! Word lists, the random word generator, and quotes.
//!
//! The built-in lists are compiled in from `assets/`, so the app works offline and on the web
//! with no fetch. Other languages load through [`WordList::from_json`] as plain data files.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::engine::QuoteLen;
use crate::rng::Rng;

/// A named list of words to sample from.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct WordList {
    pub name: String,
    #[serde(default)]
    pub language: String,
    pub words: Vec<String>,
}

const ENGLISH_200: &str = include_str!("../../../assets/words/english_200.json");
const ENGLISH_1K: &str = include_str!("../../../assets/words/english_1k.json");
const QUOTES_ENGLISH: &str = include_str!("../../../assets/quotes/english.json");

impl WordList {
    /// Names of the lists compiled into the app.
    pub const BUILTIN: [&'static str; 2] = ["english_200", "english_1k"];

    /// The 200 most common English words.
    pub fn english_200() -> &'static WordList {
        static LIST: OnceLock<WordList> = OnceLock::new();
        LIST.get_or_init(|| WordList::from_json(ENGLISH_200).expect("the bundled english_200 list is valid"))
    }

    /// 1,000 common English words.
    pub fn english_1k() -> &'static WordList {
        static LIST: OnceLock<WordList> = OnceLock::new();
        LIST.get_or_init(|| WordList::from_json(ENGLISH_1K).expect("the bundled english_1k list is valid"))
    }

    /// A built-in list by name; unknown names fall back to `english_200`.
    pub fn builtin(name: &str) -> &'static WordList {
        match name {
            "english_1k" => Self::english_1k(),
            _ => Self::english_200(),
        }
    }

    /// What a list's name reads as in the UI: `english_1k` is "english 1k".
    pub fn display_name(name: &str) -> String {
        name.replace('_', " ")
    }

    /// Parses `{"name": "...", "language": "...", "words": [...]}`. Words are trimmed, empty
    /// ones and ones containing whitespace are dropped, and a list with fewer than two
    /// usable words is an error (the generator could only repeat itself).
    pub fn from_json(json: &str) -> Result<WordList, String> {
        let mut list: WordList = serde_json::from_str(json).map_err(|e| format!("not a word list: {e}"))?;
        list.words =
            list.words.iter().map(|w| w.trim()).filter(|w| !w.is_empty() && !w.contains(char::is_whitespace)).map(str::to_owned).collect();
        if list.words.len() < 2 {
            return Err(format!("word list `{}` needs at least two words", list.name));
        }
        Ok(list)
    }
}

/// Decorations the generator adds to plain words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GenOptions {
    /// Add `. , ? ! ; : " ( ) -` as prose would.
    pub punctuation: bool,
    /// Capital letters: at the start of each sentence when there is punctuation to end one,
    /// and on about one word in four when there is not.
    pub capitals: bool,
    /// Replace about one word in ten with a number.
    pub numbers: bool,
}

impl GenOptions {
    /// The decorations that are on, by the names the UI gives them.
    pub fn labels(self) -> Vec<&'static str> {
        [(self.punctuation, "punctuation"), (self.capitals, "capitals"), (self.numbers, "numbers")]
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name))
            .collect()
    }
}

/// An endless, seeded stream of words from a list, never repeating a word immediately.
#[derive(Clone, Debug)]
pub struct Generator {
    words: Vec<String>,
    /// Running totals of per-word weights, when sampling is biased (weak-keys practice).
    cumulative: Option<Vec<f64>>,
    options: GenOptions,
    rng: Rng,
    last: Option<usize>,
    before_last: Option<usize>,
    sentence_start: bool,
}

impl Generator {
    pub fn new(list: &WordList, options: GenOptions, seed: u64) -> Self {
        Generator {
            words: list.words.clone(),
            cumulative: None,
            options,
            rng: Rng::new(seed),
            last: None,
            before_last: None,
            sentence_start: true,
        }
    }

    /// A generator that picks each word in proportion to `weight(word)`. Weights below a small
    /// floor are raised to it, so every word stays possible and the stream doesn't collapse
    /// onto a handful of words.
    pub fn weighted(list: &WordList, options: GenOptions, seed: u64, weight: impl Fn(&str) -> f64) -> Self {
        let mut total = 0.0;
        let cumulative = list
            .words
            .iter()
            .map(|w| {
                let x = weight(w);
                total += if x.is_finite() { x.max(0.05) } else { 0.05 };
                total
            })
            .collect();
        Generator { cumulative: Some(cumulative), ..Self::new(list, options, seed) }
    }

    fn pick(&mut self) -> usize {
        match &self.cumulative {
            None => self.rng.below(self.words.len()),
            Some(cumulative) => {
                let total = *cumulative.last().expect("a word list is never empty");
                let x = self.rng.unit() * total;
                cumulative.partition_point(|&c| c <= x).min(self.words.len() - 1)
            }
        }
    }

    /// The next word. Never the same as the one before, and (when the list has room) not
    /// the one before that either, so "the the" and "a of a" patterns don't appear.
    pub fn next_word(&mut self) -> String {
        let avoid_two = self.words.len() > 3;
        let mut index = self.pick();
        for _ in 0..32 {
            if Some(index) != self.last && !(avoid_two && Some(index) == self.before_last) {
                break;
            }
            index = self.pick();
        }
        if Some(index) == self.last {
            // A weighted list dominated by one word can beat the retries; step to a neighbour.
            index = (index + 1) % self.words.len();
        }
        self.before_last = self.last;
        self.last = Some(index);

        let mut word = self.words[index].clone();
        if self.options.numbers && self.rng.chance(0.1) {
            let digits = 1 + self.rng.below(4);
            word = (0..digits)
                .map(|i| {
                    // No leading zero on a multi-digit number.
                    let d = if i == 0 && digits > 1 { 1 + self.rng.below(9) } else { self.rng.below(10) };
                    char::from(b'0' + d as u8)
                })
                .collect();
        }
        if self.options.punctuation {
            word = self.punctuate(word);
        } else if self.options.capitals && self.rng.chance(0.25) {
            word = capitalise(&word);
        }
        word
    }

    fn punctuate(&mut self, mut word: String) -> String {
        if self.sentence_start {
            if self.options.capitals {
                word = capitalise(&word);
            }
            self.sentence_start = false;
        }
        let roll = self.rng.unit();
        if roll < 0.10 {
            word.push('.');
            self.sentence_start = true;
        } else if roll < 0.12 {
            word.push('?');
            self.sentence_start = true;
        } else if roll < 0.14 {
            word.push('!');
            self.sentence_start = true;
        } else if roll < 0.26 {
            word.push(',');
        } else if roll < 0.28 {
            word.push(';');
        } else if roll < 0.30 {
            word.push(':');
        } else if roll < 0.33 {
            word = format!("\"{word}\"");
        } else if roll < 0.35 {
            word = format!("({word})");
        } else if roll < 0.37 {
            word.push('-');
            let index = self.pick();
            word.push_str(&self.words[index]);
        }
        word
    }
}

/// The word with its first letter in capitals.
fn capitalise(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or(String::new(), |first| first.to_uppercase().chain(chars).collect())
}

/// A passage to type, with where it came from.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Quote {
    pub text: String,
    pub source: String,
}

impl Quote {
    /// Short is up to 120 characters, medium up to 300, long anything more.
    pub fn len_class(&self) -> QuoteLen {
        match self.text.chars().count() {
            0..=120 => QuoteLen::Short,
            121..=300 => QuoteLen::Medium,
            _ => QuoteLen::Long,
        }
    }

    /// The bundled English quotes: public-domain literature and speeches.
    pub fn all() -> &'static [Quote] {
        #[derive(Deserialize)]
        struct File {
            quotes: Vec<Quote>,
        }
        static QUOTES: OnceLock<Vec<Quote>> = OnceLock::new();
        QUOTES.get_or_init(|| serde_json::from_str::<File>(QUOTES_ENGLISH).expect("the bundled quotes are valid").quotes)
    }

    /// A random quote of the given length, avoiding `not` (the one just typed) when there
    /// is another to choose.
    pub fn pick(len: QuoteLen, rng: &mut Rng, not: Option<&str>) -> &'static Quote {
        let of_len: Vec<&'static Quote> = Self::all().iter().filter(|q| q.len_class() == len).collect();
        let fresh: Vec<&'static Quote> = of_len.iter().copied().filter(|q| Some(q.text.as_str()) != not).collect();
        let pool = if fresh.is_empty() { &of_len } else { &fresh };
        pool[rng.below(pool.len())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_bundled_lists_have_the_advertised_sizes_and_clean_words() {
        for (list, size) in [(WordList::english_200(), 200), (WordList::english_1k(), 1000)] {
            assert_eq!(list.words.len(), size, "{}", list.name);
            let unique: HashSet<&String> = list.words.iter().collect();
            assert_eq!(unique.len(), size, "{} has duplicates", list.name);
            assert!(list.words.iter().all(|w| w.chars().all(|c| c.is_ascii_lowercase())), "{}", list.name);
        }
        assert_eq!(WordList::builtin("english_1k").name, "english_1k");
        assert_eq!(WordList::builtin("nonsense").name, "english_200");
    }

    #[test]
    fn the_1k_list_starts_with_the_200_list() {
        assert_eq!(WordList::english_1k().words[..200], WordList::english_200().words[..]);
    }

    #[test]
    fn no_word_repeats_immediately() {
        let mut g = Generator::new(WordList::english_200(), GenOptions::default(), 11);
        let words: Vec<String> = (0..5000).map(|_| g.next_word()).collect();
        assert!(words.windows(2).all(|w| w[0] != w[1]));
        assert!(words.windows(3).all(|w| w[0] != w[2]), "nor the one before that");
    }

    #[test]
    fn a_two_word_list_alternates_rather_than_looping_forever() {
        let list = WordList::from_json(r#"{"name":"tiny","words":["a","b"]}"#).unwrap();
        let mut g = Generator::new(&list, GenOptions::default(), 5);
        let words: Vec<String> = (0..50).map(|_| g.next_word()).collect();
        assert!(words.windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn the_same_seed_gives_the_same_words() {
        let stream = |seed| {
            let mut g = Generator::new(WordList::english_1k(), GenOptions { punctuation: true, capitals: true, numbers: true }, seed);
            (0..200).map(|_| g.next_word()).collect::<Vec<_>>()
        };
        assert_eq!(stream(99), stream(99));
        assert_ne!(stream(99), stream(100));
    }

    #[test]
    fn plain_generation_adds_nothing_to_the_words() {
        let list = WordList::english_200();
        let mut g = Generator::new(list, GenOptions::default(), 2);
        for _ in 0..500 {
            assert!(list.words.contains(&g.next_word()));
        }
    }

    #[test]
    fn capitals_with_punctuation_open_each_sentence() {
        let mut g = Generator::new(WordList::english_200(), GenOptions { punctuation: true, capitals: true, numbers: false }, 4);
        let words: Vec<String> = (0..2000).map(|_| g.next_word()).collect();
        let starts_upper = |w: &str| w.trim_start_matches(['"', '(']).chars().next().is_some_and(char::is_uppercase);
        assert!(starts_upper(&words[0]), "the first word opens a sentence: {}", words[0]);
        let mut sentence_ends = 0;
        for pair in words.windows(2) {
            let ended = pair[0].trim_end_matches(['"', ')']).ends_with(['.', '?', '!']);
            if ended {
                sentence_ends += 1;
                assert!(starts_upper(&pair[1]), "{:?}", pair);
            }
        }
        assert!(sentence_ends > 100, "sentences end often enough to notice: {sentence_ends}");
        assert!(words.iter().any(|w| w.ends_with(',')));
        assert!(words.iter().all(|w| !w.contains(' ')));
    }

    #[test]
    fn punctuation_alone_keeps_every_letter_small() {
        let mut g = Generator::new(WordList::english_200(), GenOptions { punctuation: true, ..GenOptions::default() }, 4);
        let words: Vec<String> = (0..2000).map(|_| g.next_word()).collect();
        assert!(words.iter().all(|w| !w.chars().any(char::is_uppercase)), "no capitals");
        assert!(words.iter().any(|w| w.ends_with('.')) && words.iter().any(|w| w.ends_with(',')), "but the marks are there");
    }

    #[test]
    fn capitals_alone_start_some_words_and_add_no_marks() {
        let list = WordList::english_200();
        let mut g = Generator::new(list, GenOptions { capitals: true, ..GenOptions::default() }, 4);
        let words: Vec<String> = (0..2000).map(|_| g.next_word()).collect();
        let capitalised = words.iter().filter(|w| w.starts_with(char::is_uppercase)).count();
        assert!((300..700).contains(&capitalised), "about one in four: {capitalised}");
        assert!(words.iter().all(|w| list.words.contains(&w.to_lowercase())), "the words are otherwise the list's own");
    }

    #[test]
    fn numbers_appear_without_leading_zeros() {
        let mut g = Generator::new(WordList::english_200(), GenOptions { numbers: true, ..GenOptions::default() }, 6);
        let numbers: Vec<String> = (0..3000).map(|_| g.next_word()).filter(|w| w.chars().all(|c| c.is_ascii_digit())).collect();
        assert!(numbers.len() > 150, "about one in ten: {}", numbers.len());
        assert!(numbers.iter().all(|n| n.len() <= 4 && (n.len() == 1 || !n.starts_with('0'))));
    }

    #[test]
    fn weighting_biases_the_stream() {
        let list = WordList::english_1k();
        let mut g = Generator::weighted(list, GenOptions::default(), 8, |w| if w.contains('z') { 50.0 } else { 0.0 });
        let with_z = (0..2000).filter(|_| g.next_word().contains('z')).count();
        let share_in_list = list.words.iter().filter(|w| w.contains('z')).count() as f64 / 1000.0;
        assert!(with_z as f64 / 2000.0 > share_in_list * 10.0, "{with_z} of 2000, list share {share_in_list}");
        // The floor keeps other words possible.
        assert!(with_z < 2000);
    }

    #[test]
    fn from_json_cleans_and_validates() {
        let list = WordList::from_json(r#"{"name":"x","words":[" hi ","","two words","ok"]}"#).unwrap();
        assert_eq!(list.words, ["hi", "ok"]);
        assert!(WordList::from_json(r#"{"name":"x","words":["one"]}"#).is_err());
        assert!(WordList::from_json("[]").is_err());
    }

    #[test]
    fn every_quote_length_has_a_choice_and_plain_ascii_text() {
        let mut rng = Rng::new(1);
        for len in QuoteLen::ALL {
            let count = Quote::all().iter().filter(|q| q.len_class() == len).count();
            assert!(count >= 5, "{len:?} has only {count}");
            let first = Quote::pick(len, &mut rng, None);
            assert_eq!(first.len_class(), len);
            for _ in 0..20 {
                assert_ne!(Quote::pick(len, &mut rng, Some(&first.text)).text, first.text);
            }
        }
        for q in Quote::all() {
            assert!(q.text.is_ascii() && !q.source.is_empty(), "{}", q.text);
            assert!(!q.text.contains("  ") && q.text == q.text.trim());
        }
    }
}
