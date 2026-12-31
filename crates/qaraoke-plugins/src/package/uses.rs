//! What a package may use, once somebody said yes to it.

use serde_json::Value;

use super::Unfit;

const MOST_PLACES: usize = 5;
/// In letters. The app shows the whole name in one sentence.
const MOST_IN_PLACE: usize = 80;

/// One thing that needs a yes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Use {
    /// To load from this place and send there.
    Network(String),
    Home,
    Phones,
    Microphone,
}

impl Use {
    /// How the app keeps a yes for it.
    pub fn code(&self) -> String {
        match self {
            Self::Network(place) => format!("network {place}"),
            Self::Home => "home".to_owned(),
            Self::Phones => "phones".to_owned(),
            Self::Microphone => "microphone".to_owned(),
        }
    }

    /// Reads the field `uses`. Nobody can say yes to something that the app does not know, so that is refused.
    pub(super) fn read(uses: &Value) -> Result<Vec<Self>, Unfit> {
        let all = match uses {
            Value::Null => Some(Vec::new()),
            Value::Object(uses) => uses
                .iter()
                .map(|(name, value)| named(name, value))
                .collect(),
            _ => None,
        };
        let all: Vec<Vec<_>> = all.ok_or(Unfit::BadManifest("uses"))?;
        Ok(all.concat())
    }
}

fn named(name: &str, value: &Value) -> Option<Vec<Use>> {
    let one = match name {
        "network" => return places(value),
        "home" => Use::Home,
        "phones" => Use::Phones,
        "microphone" => Use::Microphone,
        _ => return None,
    };
    let is_wanted = value.as_bool()?;
    Some(is_wanted.then_some(one).into_iter().collect())
}

fn places(value: &Value) -> Option<Vec<Use>> {
    let mut places: Vec<Use> = Vec::new();
    for place in value.as_array()? {
        let place = place.as_str().filter(|place| is_place(place))?;
        let place = Use::Network(place.to_owned());
        if places.contains(&place) {
            return None;
        }
        places.push(place);
    }
    (1..=MOST_PLACES).contains(&places.len()).then_some(places)
}

/// Whether this is the name of a computer on the internet, such as `api.example.com`. An address in numbers says nothing
/// to a person, and letters from elsewhere can look like others. What reads an address takes `1.0x7f` for one in numbers
/// too, so the last part has to start with a letter, as all that exist do.
fn is_place(name: &str) -> bool {
    let is_part = |part: &str| {
        let fits = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        !part.is_empty() && part.bytes().all(fits) && !part.starts_with('-') && !part.ends_with('-')
    };
    let last = name.rsplit_once('.').map(|(_, last)| last);
    let is_name = |part: &str| part.starts_with(|letter: char| letter.is_ascii_lowercase());
    name.len() <= MOST_IN_PLACE && name.split('.').all(is_part) && last.is_some_and(is_name)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn network(places: &Value) -> Result<Vec<Use>, Unfit> {
        Use::read(&json!({"network": places}))
    }

    #[test]
    fn each_use_is_read_and_has_a_code() {
        let uses = json!({"network": ["b.example.com", "a-1.net"], "home": true, "phones": true,
            "microphone": true});
        let codes = Use::read(&uses).unwrap();
        let mut codes: Vec<_> = codes.iter().map(Use::code).collect();
        codes.sort();
        let expected = [
            "home",
            "microphone",
            "network a-1.net",
            "network b.example.com",
            "phones",
        ];
        assert_eq!(codes, expected);
        assert_eq!(Use::read(&Value::Null), Ok(Vec::new()));
        assert_eq!(Use::read(&json!({"home": false})), Ok(Vec::new()));
    }

    #[test]
    fn what_the_app_cannot_explain_is_refused() {
        let bad = Err(Unfit::BadManifest("uses"));
        for uses in [
            json!({"files": true}),
            json!({"home": 1}),
            json!(["home"]),
            json!("home"),
        ] {
            assert_eq!(Use::read(&uses), bad, "{uses}");
        }
    }

    #[test]
    fn a_place_is_a_name_that_a_person_can_read() {
        let bad = Err(Unfit::BadManifest("uses"));
        let longest = format!("{}.com", "a".repeat(76));
        assert_eq!(
            network(&json!([longest])),
            Ok(vec![Use::Network(longest.clone())])
        );
        for place in [
            &format!("a{longest}"),
            "",
            "localhost",
            "192.168.1.1",
            "127.0.0.0x1",
            "0x7f.0x1",
            "1.0x",
            "example.com.",
            ".example.com",
            "-a.com",
            "a-.com",
            "Example.com",
            "https://example.com",
            "example.com:80",
            "еxample.com",
            "a_b.com",
        ] {
            assert_eq!(network(&json!([place])), bad, "{place}");
        }
        let five = ["a.com", "b.com", "c.com", "d.com", "e.com"];
        assert_eq!(network(&json!(five)).unwrap().len(), 5);
        let six = [&five[..], &["f.com"]].concat();
        for places in [json!(six), json!([]), json!(["a.com", "a.com"]), json!([1])] {
            assert_eq!(network(&places), bad, "{places}");
        }
    }
}
