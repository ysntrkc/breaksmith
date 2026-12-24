//! The texts of the tray, notifications and dialogs. The pages translate themselves with i18next
//! from the same files, so this follows its rules: plurals, {{values}} and $t(nested keys).

use serde_json::Value;
use std::collections::HashMap;

/// Every language's words for days, hours and minutes, and which plural goes with which number.
/// ui/build.mjs makes it with the libraries that the pages use.
const LANGUAGES: &str = include_str!("../generated/languages.json");

pub struct Texts {
    texts: Value,
    english: Value,
    words: HashMap<String, Vec<String>>,
    english_plurals: Vec<String>,
}

pub enum Count<'a> {
    None,
    Number(i64),
    Text(&'a str),
}

fn find<'a>(texts: &'a Value, key: &str) -> Option<&'a str> {
    key.split('.').try_fold(texts, |texts, part| texts.get(part))?.as_str()
}

fn plural(plurals: &[String], count: i64) -> &str {
    let count = if count < 200 { count.max(0) } else { 100 + count % 100 };
    plurals.get(count as usize).map_or("other", String::as_str)
}

impl Texts {
    pub fn new(language: &str, texts: Value, english: Value) -> Self {
        let mut all: HashMap<String, HashMap<String, Vec<String>>> =
            serde_json::from_str(LANGUAGES).expect("languages.json is valid");
        let english_words = all.get("en").cloned().unwrap_or_default();
        let english_plurals = english_words["plurals"].clone();
        let words = all.remove(language).unwrap_or(english_words);
        Self { texts, english, words, english_plurals }
    }

    pub fn t(&self, key: &str) -> String {
        self.with(key, "count", Count::None)
    }

    pub fn count(&self, key: &str, count: i64) -> String {
        self.with(key, "count", Count::Number(count))
    }

    pub fn with(&self, key: &str, name: &str, value: Count) -> String {
        for (plurals, texts) in [(&self.words["plurals"], &self.texts), (&self.english_plurals, &self.english)] {
            let text = match value {
                Count::Number(count) if name == "count" => {
                    find(texts, &format!("{key}_{}", plural(plurals, count)))
                }
                _ => None,
            };
            if let Some(text) = text.or_else(|| find(texts, key)) {
                let value = match value {
                    Count::None => return self.nested(text),
                    Count::Number(count) => count.to_string(),
                    Count::Text(text) => text.into(),
                };
                return self.nested(&text.replace(&format!("{{{{{name}}}}}"), &value));
            }
        }
        key.into()
    }

    /// Fills in the one form the texts use: $t(utils.seconds, {'count': 10 })
    fn nested(&self, text: &str) -> String {
        let Some((before, rest)) = text.split_once("$t(") else { return text.into() };
        let Some((call, after)) = rest.split_once(')') else { return text.into() };
        let (key, options) = call.split_once(',').unwrap_or((call, ""));
        let digits: String = options.chars().filter(char::is_ascii_digit).collect();
        let inner = digits.parse().map_or_else(|_| self.t(key.trim()), |count| self.count(key.trim(), count));
        format!("{before}{inner}{after}")
    }

    /// "in about 1 hour 5 minutes"
    pub fn in_about(&self, milliseconds: i64) -> String {
        let minutes = (milliseconds.max(0) as f64 / 60_000.0).round() as usize;
        let parts = [("d", minutes / 1440), ("h", minutes / 60 % 24), ("m", minutes % 60)];
        let word = |unit: &str, count: usize| {
            let words = self.words.get(unit);
            words.and_then(|words| words.get(count)).cloned().unwrap_or_else(|| format!("{count} {unit}"))
        };
        let words: Vec<String> = parts
            .iter()
            .filter(|(_, count)| *count > 0)
            .map(|(unit, count)| word(unit, *count))
            .collect();
        let time = if words.is_empty() { word("m", 0) } else { words.join(" ") };
        self.with("utils.inAbout", "count", Count::Text(&time))
    }

    /// The default break ideas: their keys come from English, which always has all of them.
    pub fn ideas(&self, list: &str, field: &str) -> Vec<String> {
        let keys = self.english[list].as_object();
        keys.into_iter().flatten().map(|(key, _)| self.t(&format!("{list}.{key}.{field}"))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(language: &str) -> Texts {
        let read = |language: &str| {
            let path = format!("{}/../app/locales/{language}.json", env!("CARGO_MANIFEST_DIR"));
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        };
        Texts::new(language, read(language), read("en"))
    }

    #[test]
    fn translates_like_the_pages_do() {
        let turkish = texts("tr");
        assert_eq!(turkish.with("main.miniBreakIn", "seconds", Count::Number(10)), "10 saniye sonra kısa mola");
        assert_eq!(turkish.in_about(95 * 60_000), "1 saat 35 dakika içerisinde");
        assert_eq!(turkish.t("no.such.key"), "no.such.key");
        let english = texts("en");
        assert_eq!(english.count("utils.minutes", 1), "1 minute");
        assert_eq!(english.in_about(0), "in about 0 minutes");
        assert_eq!(english.in_about(59 * 60_000 + 30_000), "in about 1 hour");
    }

    /// generated/texts.json holds what i18next and humanize-duration answered for every language.
    #[test]
    fn matches_i18next_in_every_language() {
        let path = format!("{}/generated/texts.json", env!("CARGO_MANIFEST_DIR"));
        let expected: HashMap<String, Vec<(String, i64, String)>> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let mut different = vec![];
        for (language, answers) in &expected {
            let texts = texts(language);
            for (key, count, answer) in answers {
                let ours = match key.as_str() {
                    "utils.inAbout" => texts.in_about(*count),
                    key if key.ends_with("BreakIn") => texts.with(key, "seconds", Count::Number(*count)),
                    key => texts.count(key, *count),
                };
                if ours != *answer {
                    different.push(format!("{language} {key} {count}: {ours} / {answer}"));
                }
            }
        }
        assert!(expected.len() > 50);
        assert!(different.is_empty(), "{} different, such as {:#?}", different.len(), &different[..different.len().min(20)]);
    }
}
