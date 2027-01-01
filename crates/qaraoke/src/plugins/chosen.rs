//! Which scripts are on, and who has to go for another one.
//!
//! The setting has the place of each too, so this is known also while all are off, and before anybody looked into the folder.

use qaraoke_plugins::{DrawsOn, is_hash};

/// How many can lie on top.
const MOST_ON_TOP: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    /// The SHA-256 of its package.
    pub hash: String,
    pub place: DrawsOn,
}

/// Four lie on top already, and nobody goes for a fifth.
#[derive(Debug, PartialEq, Eq)]
pub struct NoRoom;

/// In the order in which they were turned on. One at most has the stage, and one the background.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ChosenScripts(Vec<Chosen>);

impl ChosenScripts {
    /// Whatever cannot be read is not on.
    pub fn read(setting: Option<&str>) -> Self {
        let mut all = Self::default();
        for one in setting.unwrap_or_default().split_whitespace() {
            let Some((hash, place)) = one.split_once(':') else {
                continue;
            };
            if let Some(place) = DrawsOn::from_code(place).filter(|_| is_hash(hash)) {
                // The rules hold for a setting from elsewhere too.
                let _ = all.turn_on(hash, place);
            }
        }
        all
    }

    pub fn write(&self) -> String {
        let all = self.0.iter();
        let all = all.map(|one| [&one.hash, one.place.code()].join(":"));
        all.collect::<Vec<_>>().join(" ")
    }

    /// The one that goes when something comes to this place. On top, nobody does.
    pub fn on(&self, place: DrawsOn) -> Option<&Chosen> {
        let mut all = self.0.iter();
        all.find(|one| one.place == place && place != DrawsOn::Top)
    }

    /// Gives the one that went for it.
    pub fn turn_on(&mut self, hash: &str, place: DrawsOn) -> Result<Option<Chosen>, NoRoom> {
        let others = self.0.iter().filter(|one| one.hash != hash);
        let on_top = others.filter(|one| one.place == DrawsOn::Top).count();
        if place == DrawsOn::Top && on_top >= MOST_ON_TOP {
            return Err(NoRoom);
        }
        self.turn_off(hash);
        let gone = self.on(place).cloned();
        if let Some(gone) = &gone {
            self.turn_off(&gone.hash);
        }
        self.0.push(Chosen {
            hash: hash.to_owned(),
            place,
        });
        Ok(gone)
    }

    pub fn turn_off(&mut self, hash: &str) {
        self.0.retain(|one| one.hash != hash);
    }

    pub fn has(&self, hash: &str) -> bool {
        self.hashes().any(|one| one == hash)
    }

    pub fn hashes(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|one| one.hash.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(number: usize) -> String {
        format!("{number:064}")
    }

    /// Turns them on in this order.
    fn chosen(places: &[DrawsOn]) -> ChosenScripts {
        let mut all = ChosenScripts::default();
        for (number, place) in places.iter().enumerate() {
            all.turn_on(&hash(number), *place).unwrap();
        }
        all
    }

    fn numbers(all: &ChosenScripts) -> Vec<usize> {
        all.hashes().map(|hash| hash.parse().unwrap()).collect()
    }

    use DrawsOn::{Background, Stage, Top};

    #[test]
    fn the_last_one_has_the_stage_and_the_background() {
        let mut all = chosen(&[Top, Stage, Background, Top]);
        assert_eq!(numbers(&all), [0, 1, 2, 3]);
        let gone = all.turn_on(&hash(4), Stage).unwrap();
        assert_eq!(gone.unwrap().hash, hash(1));
        let gone = all.turn_on(&hash(5), Background).unwrap();
        assert_eq!(gone.unwrap().hash, hash(2));
        assert_eq!(numbers(&all), [0, 3, 4, 5]);
        assert_eq!(all.on(Stage).unwrap().hash, hash(4));
        assert_eq!(all.on(Top), None);
        // Nobody goes for one that is there already.
        assert_eq!(all.turn_on(&hash(4), Stage), Ok(None));
    }

    #[test]
    fn four_lie_on_top_and_a_fifth_changes_nothing() {
        let mut all = chosen(&[Top, Top, Top, Top]);
        assert_eq!(all.turn_on(&hash(4), Top), Err(NoRoom));
        assert_eq!(numbers(&all), [0, 1, 2, 3]);
        assert_eq!(all.turn_on(&hash(4), Stage), Ok(None));
        // One of the four needs no more room.
        assert_eq!(all.turn_on(&hash(0), Top), Ok(None));
        assert_eq!(numbers(&all), [1, 2, 3, 4, 0]);
        all.turn_off(&hash(2));
        assert!(!all.has(&hash(2)) && all.has(&hash(3)));
        assert_eq!(all.turn_on(&hash(5), Top), Ok(None));
    }

    #[test]
    fn the_setting_keeps_the_order_and_the_places() {
        let all = chosen(&[Top, Stage, Background]);
        let setting = all.write();
        let [a, b, c] = [0, 1, 2].map(hash);
        assert_eq!(setting, format!("{a}:top {b}:stage {c}:background"));
        assert_eq!(ChosenScripts::read(Some(&setting)), all);
        assert_eq!(ChosenScripts::read(None).write(), "");
    }

    #[test]
    fn what_cannot_be_read_in_the_setting_is_not_on() {
        let good = hash(1);
        let setting = format!("x:top {good} {good}:roof :top {good}:stage ../a:top");
        assert_eq!(
            ChosenScripts::read(Some(&setting)).write(),
            format!("{good}:stage")
        );
        let many = (0..6).map(|number| format!("{}:top", hash(number)));
        let many = ChosenScripts::read(Some(&many.collect::<Vec<_>>().join(" ")));
        assert_eq!(numbers(&many), [0, 1, 2, 3]);
    }
}
