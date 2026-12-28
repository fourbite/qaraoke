use super::*;

/// The words of a list, each with `|` between its pieces.
fn words(list: &str) -> Vec<&str> {
    let lines = list.lines().filter(|line| !line.starts_with('#'));
    lines.flat_map(str::split_whitespace).collect()
}

fn split(word: &str) -> String {
    let mut starts = syllables(word);
    starts.push(word.len());
    let pieces: Vec<_> = starts.windows(2).map(|at| &word[at[0]..at[1]]).collect();
    pieces.join("|")
}

/// The words of a list that are split in another way than the list says, as they are split.
fn wrong(list: &str) -> Vec<String> {
    let words = words(list).into_iter();
    let split = words.map(|right| (right, split(&right.replace('|', ""))));
    let wrong = split.filter(|(right, split)| right != split);
    wrong.map(|(_, split)| split).collect()
}

#[test]
fn thai_words_are_split_as_they_are_sung() {
    let list = include_str!("words.txt");
    assert!(words(list).len() >= 200);
    assert_eq!(wrong(list), [""; 0]);
}

#[test]
fn most_words_that_the_rules_were_not_made_with_are_right_too() {
    let list = include_str!("unseen.txt");
    assert_eq!(wrong(list), [""; 0]);
}
