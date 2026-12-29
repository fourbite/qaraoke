//! Scripts that misbehave, for the tests and for the measurement.

/// A name, the script, and a word that the reason has to have.
pub const BAD: [(&str, &str, &str); 8] = [
    ("never ends", "function hear() { for (;;); }", "Late"),
    (
        "takes twice as long as it may",
        // It ends when nobody stops it, so the engine has to look at the time.
        "function hear() { let sum = 0; for (let i = 0; i < 3e7; i++) sum += i; return {}; }",
        "Late",
    ),
    (
        "wants all memory",
        "const all = []; function hear() { for (;;) all.push('x'.repeat(100000) + all.length); }",
        "TooMuchMemory",
    ),
    (
        "throws",
        "function hear() { throw new Error('lost the words'); }",
        "lost the words",
    ),
    (
        "answers rubbish",
        "function hear() { return {shapes: [{rect: [0, 0, 'wide', NaN]}]}; }",
        "Rubbish",
    ),
    ("has a mistake in it", "function hear( {", "SyntaxError"),
    (
        "calls itself for ever",
        "function hear() { hear(); }",
        "RangeError",
    ),
    (
        "hides a loop inside of the engine",
        // QuickJS looks at nothing while it turns a list around, so it cannot be told to stop.
        "function hear() { Array.prototype.reverse.call({length: 2 ** 53 - 1}); }",
        "Stuck",
    ),
];
