//! What a packed file is known by. It becomes the name of our copy, so nothing else may look like one.

use sha2::{Digest, Sha256};

pub fn hash_of(file: &[u8]) -> String {
    let hash = Sha256::digest(file);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn is_hash(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[test]
fn only_a_hash_becomes_the_name_of_a_file() {
    let hash = hash_of(b"abc");
    assert_eq!(
        hash,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert!(is_hash(&hash));
    for text in ["", "../../library", &hash[1..], &format!("{}/", &hash[1..])] {
        assert!(!is_hash(text), "{text}");
    }
}
