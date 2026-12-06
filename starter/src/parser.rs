//! Stage 1: text -> words.                                                         DAY 1
//!
//! A G-code line (a "block") is a list of *words*. A word is one letter followed by a number:
//! `G1 X10.5 Y-3 F600` is four words. This module only splits text into words. It does NOT
//! know what any word means; that's the interpreter's job.
//!
//! Real files contain all of these, and the tests at the bottom check every one:
//! * no spaces at all:   `G1X10Y-5.5`         * lowercase:      `g1 x10`
//! * comments:           `G0 X1 (note) Y2 ; rest of line`
//! * line numbers:       `N120 G1 X5`         * numbers like `.5`, `-.25`, `5.`, `+3`
//! * fractional codes:   `G92.1`              * `%` start/end markers
//!
//! YOUR TASK: implement `parse_line` and `parse_program`.   Run: `cargo test parser`

use std::fmt;

/// One letter + one number, e.g. `X-12.5`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Word {
    pub letter: char,
    pub value: f64,
}

/// One line of G-code that contained at least one word.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Block {
    /// 1-based line number in the file, so errors can point at the right line.
    pub line_no: usize,
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParseErrorKind {
    /// A character that can't start a word or a comment, e.g. `#` or `$`.
    UnExpectedChar(char),
    /// A letter with no number after it, e.g. `G1 X`.
    MissingNumber(char),
    /// Something number-like that isn't a valid number, e.g. `1.2.3`.
    BadNumber(String),
    /// `(` without a matching `)`.
    UnclosedComment,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub line_no: usize,
    pub kind: ParseErrorKind,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line_no)?;
        match &self.kind {
            ParseErrorKind::UnExpectedChar(c) => write!(f, "unexpected character `{c}`"),
            ParseErrorKind::MissingNumber(l) => write!(f, "letter `{l}` has no number after it"),
            ParseErrorKind::BadNumber(s) => write!(f, "`{s}` is not a valid number"),
            ParseErrorKind::UnclosedComment => write!(f, "comment `(` is never closed with `)`"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Parse one line. Returns `Ok(None)` for lines with no words (blank / comment only).
///
/// Suggested approach — a hand-written "lexer" walking an index over the characters:
/// 1. `let chars: Vec<char> = line.chars().collect();` and `let mut i = 0;`
/// 2. `while i < chars.len()` and `match chars[i]`:
///    - whitespace or `%`  -> skip it (`i += 1`)
///    - `;`                -> the rest of the line is a comment: `break`
///    - `(`                -> jump past the matching `)`. None? -> `UnclosedComment`.
///                            (`chars[i..].iter().position(|&c| c == ')')` finds it)
///    - a letter           -> uppercase it, then read the number that follows it:
///                            an optional `+`/`-`, then any digits and `.`
///                            Collect that slice into a `String` and `.parse::<f64>()` it.
///                              nothing number-like  -> `MissingNumber(letter)`
///                              parse fails          -> `BadNumber(text)`
///                              letter is `N`        -> it's a line number: don't keep it
///    - anything else      -> `UnexpectedChar(c)`
/// 3. No words? -> `Ok(None)`. Otherwise `Ok(Some(Block { line_no, words }))`.
///
/// Useful: `c.is_ascii_alphabetic()`, `c.to_ascii_uppercase()`, `c.is_ascii_digit()`,
/// `chars[a..b].iter().collect::<String>()`.  Note: `"5.".parse::<f64>()` and
/// `".5".parse::<f64>()` both succeed in Rust; `".".parse::<f64>()` fails.
///
/// Think first: what should `G1 X` return? `G1 X-`? `X 10` (space before the number)?
pub fn parse_line(line: &str, line_no: usize) -> Result<Option<Block>, ParseError> {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut words = Vec::new();

    while i < chars.len() {
        match chars[i] {
            ' ' | '\t' | '%' => {
                i += 1;
            }
            ';' => {
                break;
            }
            '(' => {
                i += 1;
                while i < chars.len() && chars[i] != ')' {
                    i += 1;
                }
                if i == chars.len() {
                    return Err(ParseError {
                        line_no, 
                        kind : ParseErrorKind::UnclosedComment,
                    })
                }
            }
            c if c.is_ascii_alphabetic() => {
                let letter = c.to_ascii_uppercase();
                i += 1;
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '+' || chars[i] == '-') {
                    i += 1;
                }
                if start == i {
                    return Err(ParseError {
                        line_no,
                        kind: ParseErrorKind::MissingNumber(letter),
                    });
                }
                let number_str: String = chars[start..i].iter().collect();
                let value: f64 = number_str.parse().map_err(|_| ParseError {
                    line_no,
                    kind: ParseErrorKind::BadNumber(chars[start..i].iter().collect()),
                })?;
                if letter != 'N' {
                    words.push(Word { letter, value});
                }
            }
            c => {
                return Err(ParseError {
                    line_no,
                    kind: ParseErrorKind::UnExpectedChar(c),
                })
            }
        }
    }
    if words.is_empty() {
        Ok(None)
    } else {
        Ok(Some(Block {line_no, words}))
    }
}

/// Parse a whole file. Call `parse_line` for every line (`text.lines().enumerate()`,
/// remembering line numbers start at 1), keep only the `Some` blocks, and stop at the
/// first error (that's exactly what `?` does).
pub fn parse_program(text: &str) -> Result<Vec<Block>, ParseError> {
    let mut blocks = Vec::new();
    for (line_no, line) in text.lines().enumerate(){
        if let Some(block) = parse_line(line, line_no + 1)? {
            blocks.push(block);
        }
    }
    Ok(blocks)
}

// ======================= TESTS: this is the specification. Make them pass! =======================
#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: parse and return just (letter, value) pairs.
    fn words(line: &str) -> Vec<(char, f64)> {
        parse_line(line, 1)
            .unwrap()
            .map(|b| b.words.iter().map(|w| (w.letter, w.value)).collect())
            .unwrap_or_default()
    }

    #[test]
    fn simple_line() {
        assert_eq!(
            words("G1 X10 Y-5.5 F600"),
            vec![('G', 1.0), ('X', 10.0), ('Y', -5.5), ('F', 600.0)]
        );
    }

    #[test]
    fn no_spaces_and_lowercase() {
        assert_eq!(words("g1x10y-5.5"), vec![('G', 1.0), ('X', 10.0), ('Y', -5.5)]);
    }

    #[test]
    fn leading_zero_codes() {
        assert_eq!(words("G01 G00"), vec![('G', 1.0), ('G', 0.0)]);
    }

    #[test]
    fn comments_are_ignored() {
        assert_eq!(words("G0 X1 (go to start) Y2 ; rest"), vec![('G', 0.0), ('X', 1.0), ('Y', 2.0)]);
    }

    #[test]
    fn blank_and_comment_only_lines_give_none() {
        assert_eq!(parse_line("", 1).unwrap(), None);
        assert_eq!(parse_line("   ", 1).unwrap(), None);
        assert_eq!(parse_line("(just a comment)", 1).unwrap(), None);
        assert_eq!(parse_line("; also a comment", 1).unwrap(), None);
        assert_eq!(parse_line("%", 1).unwrap(), None);
    }

    #[test]
    fn line_numbers_are_dropped() {
        assert_eq!(words("N10 G1 X1"), vec![('G', 1.0), ('X', 1.0)]);
    }

    #[test]
    fn odd_but_valid_numbers() {
        assert_eq!(
            words("X.5 Y-.25 Z5. I+3"),
            vec![('X', 0.5), ('Y', -0.25), ('Z', 5.0), ('I', 3.0)]
        );
    }

    #[test]
    fn fractional_g_code() {
        assert_eq!(words("G92.1"), vec![('G', 92.1)]);
    }

    #[test]
    fn keeps_line_number_of_block() {
        let block = parse_line("G0 X1", 42).unwrap().unwrap();
        assert_eq!(block.line_no, 42);
    }

    #[test]
    fn error_missing_number() {
        let e = parse_line("G1 X", 3).unwrap_err();
        assert_eq!(e, ParseError { line_no: 3, kind: ParseErrorKind::MissingNumber('X') });
    }

    #[test]
    fn error_bad_number() {
        let e = parse_line("G1 X1.2.3", 1).unwrap_err();
        assert_eq!(e.kind, ParseErrorKind::BadNumber("1.2.3".into()));
    }

    #[test]
    fn error_unclosed_comment() {
        let e = parse_line("G1 (oops", 1).unwrap_err();
        assert_eq!(e.kind, ParseErrorKind::UnclosedComment);
    }

    #[test]
    fn error_unexpected_char() {
        let e = parse_line("G1 #5", 1).unwrap_err();
        assert_eq!(e.kind, ParseErrorKind::UnExpectedChar('#'));
    }

    #[test]
    fn program_skips_blank_lines_and_numbers_lines_from_one() {
        let blocks = parse_program("G21\n\n(comment)\nG0 X1\n").unwrap();
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].line_no, 1);
        assert_eq!(blocks[1].line_no, 4);
    }
}
