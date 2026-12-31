//! Scripts that misbehave.

use crate::script::Miss;

/// How a script goes wrong, and why it is stopped then. The text of an error has these words.
pub enum Expected {
    Is(Miss),
    Threw(&'static str),
    Wrong(&'static str),
}

use Expected::{Is, Threw, Wrong};

/// What it does, how it does that, and the reason for the end.
pub const BAD: [(&str, &str, Expected); 8] = [
    (
        "never ends",
        "function hear() { for (;;); }",
        Is(Miss::Late),
    ),
    (
        "takes far longer than it may",
        // It ends when nobody stops it.
        "function hear() { let sum = 0; for (let i = 0; i < 3e7; i++) sum += i; return {}; }",
        Is(Miss::Late),
    ),
    (
        "wants all memory",
        "const all = []; function hear() { for (;;) all.push('x'.repeat(100000) + all.length); }",
        Is(Miss::TooMuchMemory),
    ),
    (
        "throws",
        "function hear() { throw new Error('lost the words'); }",
        Threw("lost the words"),
    ),
    (
        "answers rubbish",
        "function hear() { return {parts: [{name: 'a', shapes: [{rect: [0, 0, 'wide', NaN]}]}]}; }",
        Wrong("4 numbers"),
    ),
    (
        "has a mistake in it",
        "function hear( {",
        Threw("SyntaxError"),
    ),
    (
        "calls itself for ever",
        "function hear() { hear(); }",
        Threw("RangeError"),
    ),
    (
        "hides a loop inside of the engine",
        // QuickJS looks at nothing while it turns a list around, so it cannot be told to stop.
        "function hear() { Array.prototype.reverse.call({length: 2 ** 53 - 1}); }",
        Is(Miss::Stuck),
    ),
];
