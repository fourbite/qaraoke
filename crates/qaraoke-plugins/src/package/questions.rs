//! What a package asks the person who uses it. The app asks in its own way, and keeps each answer as a text.

use serde_json::Value;

use super::{
    Unfit, is_id,
    text::{Line, allowed, line},
};

const MOST_QUESTIONS: usize = 8;
const MOST_CHOICES: usize = 20;
/// In characters.
const MOST_IN_NAME: usize = 40;
pub const MOST_IN_ANSWER: usize = 40;
/// A larger number says nothing to a person.
const LARGEST: i64 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub id: String,
    pub name: Line,
    pub kind: Kind,
    /// The answer until somebody gives another one.
    pub start: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Up to 40 characters on one line, or none.
    Text,
    Number {
        from: i64,
        to: i64,
        step: i64,
    },
    /// Each has a name for the package, which is the answer, and one for people.
    Choice(Vec<(String, Line)>),
    /// `on` or `off`.
    Switch,
}

impl Question {
    /// Reads the field `settings`.
    pub(super) fn read_all(questions: &Value) -> Result<Vec<Self>, Unfit> {
        if questions.is_null() {
            return Ok(Vec::new());
        }
        let all = questions
            .as_array()
            .filter(|all| all.len() <= MOST_QUESTIONS);
        let all = all.and_then(|all| all.iter().map(Self::read).collect::<Option<Vec<_>>>());
        let all = all.filter(|all| are_different(all.iter().map(|one| &one.id)));
        all.ok_or(Unfit::BadManifest("settings"))
    }

    fn read(question: &Value) -> Option<Self> {
        let kind = Kind::read(question)?;
        let question = Self {
            id: name(&question["id"])?,
            name: Line::read(&question["name"], MOST_IN_NAME)?,
            start: kind.read_start(&question["start"])?,
            kind,
        };
        question.fits(&question.start).then_some(question)
    }

    /// Whether this can be the answer. One that was kept may be from another version, which asked something else.
    pub fn fits(&self, answer: &str) -> bool {
        match &self.kind {
            Kind::Text => {
                answer.is_empty() || line(answer, MOST_IN_ANSWER).as_deref() == Some(answer)
            }
            Kind::Number { from, to, step } => answer.parse().is_ok_and(|number: i64| {
                (*from..=*to).contains(&number) && (number - from) % step == 0
            }),
            Kind::Choice(choices) => choices.iter().any(|(id, _)| id == answer),
            Kind::Switch => ["on", "off"].contains(&answer),
        }
    }

    /// An answer as the script gets it, with the type that `start` has in the file.
    pub fn value(&self, answer: &str) -> Value {
        match &self.kind {
            Kind::Text | Kind::Choice(_) => answer.into(),
            Kind::Number { .. } => answer.parse::<i64>().unwrap_or_default().into(),
            Kind::Switch => (answer == "on").into(),
        }
    }

    /// The answer some steps further, or back when negative. Numbers stop at both ends, choices go round. `None` for a text.
    pub fn step(&self, answer: &str, by: i8) -> Option<String> {
        match &self.kind {
            Kind::Text => None,
            Kind::Number { from, to, step } => {
                let last = from + (to - from) / step * step;
                let number = answer.parse::<i64>().ok()? + i64::from(by) * step;
                Some(number.clamp(*from, last).to_string())
            }
            Kind::Choice(choices) => {
                let place = choices.iter().position(|(id, _)| id == answer)?;
                let place = (place as i64 + i64::from(by)).rem_euclid(choices.len() as i64);
                Some(choices[place as usize].0.clone())
            }
            Kind::Switch => Some(on_or_off(answer != "on")),
        }
    }
}

impl Kind {
    fn read(question: &Value) -> Option<Self> {
        match question["kind"].as_str()? {
            "text" => Some(Self::Text),
            "number" => Self::read_number(question),
            "choice" => Self::read_choice(question),
            "switch" => Some(Self::Switch),
            _ => None,
        }
    }

    /// The first answer as a text. In the file it has the type that fits the question.
    fn read_start(&self, start: &Value) -> Option<String> {
        match (self, start) {
            (Self::Text | Self::Choice(_), Value::String(text)) => Some(text.clone()),
            (Self::Number { .. }, Value::Number(number)) => Some(number.as_i64()?.to_string()),
            (Self::Switch, Value::Bool(is_on)) => Some(on_or_off(*is_on)),
            _ => None,
        }
    }

    fn read_number(question: &Value) -> Option<Self> {
        let number = |field: &str| {
            let number = question[field].as_i64()?;
            (-LARGEST..=LARGEST).contains(&number).then_some(number)
        };
        let step = if question["step"].is_null() {
            1
        } else {
            number("step")?
        };
        let (from, to) = (number("from")?, number("to")?);
        (from < to && step > 0).then_some(Self::Number { from, to, step })
    }

    fn read_choice(question: &Value) -> Option<Self> {
        let choice = |choice: &Value| {
            let text = Line::read(&choice["name"], MOST_IN_NAME)?;
            Some((name(&choice["id"])?, text))
        };
        let choices = question["choices"].as_array()?;
        let choices: Vec<_> = choices.iter().map(choice).collect::<Option<_>>()?;
        let fits = (2..=MOST_CHOICES).contains(&choices.len())
            && are_different(choices.iter().map(|(id, _)| id));
        fits.then_some(Self::Choice(choices))
    }
}

/// What somebody typed, as an answer to a question for a text.
pub fn answer_of(text: &str) -> String {
    let text: String = allowed(text).collect();
    let text: String = text.trim().chars().take(MOST_IN_ANSWER).collect();
    text.trim_end().to_owned()
}

fn name(value: &Value) -> Option<String> {
    let name = value.as_str()?;
    is_id(name, 1).then(|| name.to_owned())
}

fn on_or_off(is_on: bool) -> String {
    if is_on { "on" } else { "off" }.to_owned()
}

fn are_different<'a>(names: impl Iterator<Item = &'a String> + Clone) -> bool {
    let mut places = names.clone().enumerate();
    places.all(|(place, name)| names.clone().take(place).all(|other| other != name))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn text() -> Value {
        json!({"id": "left", "name": {"th": "ซ้าย", "en": "Left"}, "kind": "text", "start": "Red"})
    }

    fn number() -> Value {
        json!({"id": "speed", "name": "Speed", "kind": "number", "from": 1, "to": 10, "step": 4, "start": 5})
    }

    fn choice() -> Value {
        json!({"id": "side", "name": "Side", "kind": "choice", "start": "b",
            "choices": [{"id": "a", "name": "A"}, {"id": "b", "name": "B"}, {"id": "c", "name": "C"}]})
    }

    fn switch() -> Value {
        json!({"id": "lamp", "name": "Lamp", "kind": "switch", "start": true})
    }

    fn with(mut question: Value, field: &str, value: Value) -> Value {
        question[field] = value;
        question
    }

    fn one(question: Value) -> Question {
        let mut all = Question::read_all(&json!([question])).unwrap();
        all.remove(0)
    }

    fn is_refused(questions: &Value) -> bool {
        Question::read_all(questions) == Err(Unfit::BadManifest("settings"))
    }

    #[test]
    fn each_kind_of_question_is_read() {
        let all = json!([text(), number(), choice(), switch()]);
        let all = Question::read_all(&all).unwrap();
        let starts: Vec<_> = all.iter().map(|one| one.start.as_str()).collect();
        assert_eq!(starts, ["Red", "5", "b", "on"]);
        assert_eq!((&*all[0].name.thai, &*all[0].name.english), ("ซ้าย", "Left"));
        assert_eq!(Question::read_all(&Value::Null), Ok(Vec::new()));
        let without_step = with(number(), "step", Value::Null);
        let kind = Kind::Number {
            from: 1,
            to: 10,
            step: 1,
        };
        assert_eq!(one(without_step).kind, kind);
        assert_eq!(one(with(text(), "start", json!(""))).start, "");
    }

    #[test]
    fn a_script_gets_an_answer_with_the_type_of_its_start() {
        for question in [text(), number(), choice(), switch()] {
            let read = one(question.clone());
            assert_eq!(read.value(&read.start), question["start"]);
        }
        assert_eq!(one(switch()).value("off"), json!(false));
        assert_eq!(one(number()).value("9"), json!(9));
    }

    #[test]
    fn a_question_that_makes_no_sense_is_refused() {
        for bad in [
            with(text(), "kind", json!("color")),
            with(text(), "id", json!("Left")),
            with(text(), "id", json!("")),
            with(text(), "name", json!("a".repeat(41))),
            with(text(), "name", json!("a\u{200b}")),
            with(text(), "start", json!("a".repeat(41))),
            with(text(), "start", json!(" a")),
            with(text(), "start", Value::Null),
            with(number(), "start", json!(4)),
            with(number(), "start", json!(13)),
            with(number(), "start", json!("5")),
            with(number(), "start", json!(5.5)),
            with(text(), "start", json!(5)),
            with(number(), "from", json!(10)),
            with(with(number(), "from", json!(5)), "to", json!(5)),
            with(number(), "from", json!(-1_000_001)),
            with(number(), "to", json!(1_000_001)),
            with(number(), "step", json!(0)),
            with(number(), "step", json!("1")),
            with(choice(), "start", json!("d")),
            with(choice(), "choices", json!([{"id": "b", "name": "B"}])),
            with(
                choice(),
                "choices",
                json!([{"id": "b", "name": "B"}, {"id": "b", "name": "C"}]),
            ),
            with(
                choice(),
                "choices",
                json!([{"id": "b", "name": "B"}, {"id": "c"}]),
            ),
            with(switch(), "start", json!("on")),
        ] {
            assert!(is_refused(&json!([bad])), "{bad}");
        }
        assert!(is_refused(&json!([text(), text()])), "the same name twice");
        assert!(is_refused(&json!({})));
    }

    #[test]
    fn there_are_up_to_8_questions_and_20_choices() {
        let questions = |count: usize| {
            let all = (0..count).map(|number| with(text(), "id", json!(format!("q{number}"))));
            Value::Array(all.collect())
        };
        assert_eq!(Question::read_all(&questions(8)).unwrap().len(), 8);
        assert!(is_refused(&questions(9)));
        let choices = |count: usize| {
            let all = (0..count).map(|number| json!({"id": format!("c{number}"), "name": "C"}));
            let choices = with(choice(), "choices", Value::Array(all.collect()));
            json!([with(choices, "start", json!("c0"))])
        };
        assert!(Question::read_all(&choices(20)).is_ok());
        assert!(is_refused(&choices(21)));
    }

    #[test]
    fn a_step_leads_to_the_next_answer() {
        let speed = one(number());
        let steps = |from: &str| [-1, 1].map(|by| speed.step(from, by).unwrap());
        assert_eq!(steps("5"), ["1", "9"]);
        // 13 would be too much, and 10 is no step.
        assert_eq!(steps("9"), ["5", "9"]);
        assert_eq!(steps("1"), ["1", "5"]);
        assert_eq!(speed.step("fast", 1), None);
        // -6, -2, 2, 6 and 10.
        let below = with(with(number(), "from", json!(-6)), "start", json!(2));
        let below = one(below);
        let steps = |from: &str| [-1, 1].map(|by| below.step(from, by).unwrap());
        assert_eq!([steps("-6"), steps("6")], [["-6", "-2"], ["2", "10"]]);
        let side = one(choice());
        let steps = |from: &str| [-1, 1].map(|by| side.step(from, by).unwrap());
        assert_eq!([steps("a"), steps("c")], [["c", "b"], ["b", "a"]]);
        assert_eq!(side.step("d", 1), None);
        let lamp = one(switch());
        assert_eq!(lamp.step("on", 1).unwrap(), "off");
        assert_eq!(lamp.step("off", -1).unwrap(), "on");
        assert_eq!(one(text()).step("Red", 1), None);
    }

    #[test]
    fn an_answer_from_another_version_may_not_fit() {
        for (question, good, bad) in [
            (text(), "", "a\nb"),
            (number(), "9", "10"),
            (choice(), "c", "d"),
            (switch(), "off", ""),
        ] {
            let question = one(question);
            assert!(question.fits(good) && !question.fits(bad), "{question:?}");
        }
        assert!(!one(number()).fits("-3"));
    }

    #[test]
    fn what_is_typed_becomes_an_answer_that_fits() {
        let team = one(text());
        let long = format!("{} b", "a".repeat(39));
        let [most, more] = [5, 6].map(|count| format!("ก{}", "\u{e48}".repeat(count)));
        for (typed, answer) in [
            (" the\u{202e} reds \n", "the reds"),
            ("", ""),
            (&*long, &*"a".repeat(39)),
            (&*more, &*most),
        ] {
            assert_eq!(answer_of(typed), answer);
            assert!(team.fits(answer));
        }
    }
}
