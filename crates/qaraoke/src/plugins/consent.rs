//! What a person allowed a package and answered to its questions. It is about one file: another one with the same name gets
//! nothing of it without a question.

use std::collections::BTreeMap;

use qaraoke_plugins::{PackageAbout, Question, Use};
use serde_json::{Value, json};

use crate::{host::Host, scripts::mentions};

/// The number of the question that the app asks. A yes to an earlier one says nothing about what that one did not tell: the
/// first did not say what a script hears, and asked about things that no version had yet. The second did not say that it hears
/// the queue, and what it can do.
const QUESTION: u64 = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Consent {
    /// The SHA-256 of the file that somebody said yes to.
    pub hash: String,
    /// Who made that file.
    pub by: String,
    /// Which question that was.
    question: u64,
    /// The codes of what it may use.
    yes: Vec<String>,
    /// The codes of what was asked, and taken back since then. They stay when a version does not ask, for the next one that does.
    no: Vec<String>,
    /// By the id of each question.
    answers: BTreeMap<String, String>,
}

const CONSENT: &str = "plugin:";
const MEMORY: &str = "plugin_memory:";

/// The setting with it. It has the name that all versions of a package share.
pub fn setting_of(about: &PackageAbout) -> String {
    [CONSENT, &about.id].concat()
}

/// The setting with what its script remembers. It is no part of the consent, which is read all the time and is far smaller.
pub fn memory_of(about: &PackageAbout) -> String {
    [MEMORY, &about.id].concat()
}

/// The settings with what was kept for this very file. What was said to it still names its package when our copy is damaged.
pub fn kept_for(hash: &str, host: &Host) -> Vec<String> {
    let all = host.settings_with(CONSENT).into_iter();
    let of_file = all.filter(|(_, consent)| Consent::read(Some(consent)).hash == hash);
    let ids = of_file.filter_map(|(name, _)| name.strip_prefix(CONSENT));
    ids.flat_map(|id| [CONSENT, MEMORY].map(|kind| [kind, id].concat()))
        .collect()
}

/// The settings in which any script, also one that is gone, remembers this name.
pub fn memories_with(name: &str, host: &Host) -> Vec<String> {
    let knows_it = |kept: &str| {
        let kept = serde_json::from_str::<Value>(kept);
        kept.is_ok_and(|kept| mentions(&kept["value"], name))
    };
    let all = host.settings_with(MEMORY).into_iter();
    let with_it = all.filter(|(_, kept)| knows_it(kept));
    with_it.map(|(setting, _)| setting.to_owned()).collect()
}

impl Consent {
    /// Whatever cannot be read allows nothing.
    pub fn read(text: Option<&str>) -> Self {
        let value: Value = text
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default();
        let list = |name: &str| {
            let list = value[name].as_array().into_iter().flatten();
            let list = list.filter_map(Value::as_str);
            list.map(str::to_owned).collect()
        };
        let text_of = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
        let question = value["question"].as_u64().unwrap_or(1);
        let uses = |name| {
            if question < QUESTION {
                Vec::new()
            } else {
                list(name)
            }
        };
        let answers = value["answers"].as_object().into_iter().flatten();
        let answers =
            answers.filter_map(|(id, answer)| Some((id.clone(), answer.as_str()?.into())));
        Self {
            hash: text_of("hash"),
            by: text_of("by"),
            question,
            yes: uses("yes"),
            no: uses("no"),
            answers: answers.collect(),
        }
    }

    pub fn write(&self) -> String {
        let Self {
            hash,
            by,
            question,
            yes,
            no,
            answers,
        } = self;
        json!({"hash": hash, "by": by, "question": question, "yes": yes, "no": no, "answers": answers}).to_string()
    }

    /// The one for this file, after a yes to all that was shown. What somebody took back before stays that way. A yes to what this
    /// version cannot give (`gives`) is none, so that the one that can has to ask.
    pub fn for_file(&self, hash: &str, about: &PackageAbout, gives: fn(&Use) -> bool) -> Self {
        let given = about.uses.iter().filter(|wanted| gives(wanted));
        let codes = given.map(Use::code);
        let yes = codes.filter(|code| !self.no.contains(code)).collect();
        let of_question = |question: &Question| {
            let answer = self.answers.get(&question.id)?;
            Some((question.id.clone(), answer.clone()))
        };
        Self {
            hash: hash.to_owned(),
            by: about.by.clone(),
            question: QUESTION,
            yes,
            no: self.no.clone(),
            answers: about.questions.iter().filter_map(of_question).collect(),
        }
    }

    /// Without what nobody was asked about: only what `before` has a yes for.
    pub fn with_yes_of(mut self, before: &Self) -> Self {
        self.yes.retain(|code| before.yes.contains(code));
        self
    }

    /// Whether somebody heard what its script does before they said yes.
    pub fn is_about_scripts(&self) -> bool {
        self.question >= QUESTION
    }

    pub fn allows(&self, wanted: &Use) -> bool {
        self.yes.contains(&wanted.code())
    }

    /// Whether nobody was asked about this yet.
    pub fn is_new(&self, wanted: &Use) -> bool {
        !self.allows(wanted) && !self.is_taken_back(wanted)
    }

    pub fn is_taken_back(&self, wanted: &Use) -> bool {
        self.no.contains(&wanted.code())
    }

    pub fn allow(&mut self, wanted: &Use, is_allowed: bool) {
        let code = wanted.code();
        self.yes.retain(|one| *one != code);
        self.no.retain(|one| *one != code);
        let list = if is_allowed {
            &mut self.yes
        } else {
            &mut self.no
        };
        list.push(code);
    }

    /// The answer that was given, when it still fits, or the one that the package starts with.
    pub fn answer<'a>(&'a self, question: &'a Question) -> &'a str {
        let answer = self.answers.get(&question.id);
        let answer = answer.filter(|answer| question.fits(answer));
        answer.unwrap_or(&question.start)
    }

    pub fn set_answer(&mut self, question: &Question, answer: String) {
        self.answers.insert(question.id.clone(), answer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_yes_to_an_earlier_question_allows_nothing() {
        let kept = |question: Value| {
            let mut kept =
                json!({"hash": "a", "by": "Somebody", "yes": ["home"], "no": ["phones"]});
            if !question.is_null() {
                kept["question"] = question;
            }
            Consent::read(Some(&kept.to_string()))
        };
        // The first question had no number yet.
        for question in [Value::Null, json!(QUESTION - 1)] {
            let consent = kept(question);
            assert!(!consent.allows(&Use::Home) && consent.is_new(&Use::Home));
            assert!(!consent.is_taken_back(&Use::Phones) && !consent.is_about_scripts());
        }
        let consent = kept(json!(QUESTION));
        assert!(consent.allows(&Use::Home) && consent.is_taken_back(&Use::Phones));
        assert!(consent.is_about_scripts());
        assert_eq!(Consent::read(Some(&consent.write())), consent);
    }
}
