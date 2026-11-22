//! Stage 1: text -> words.
//!
//! A G-code line (a "block") is a list of *words*. A word is one letter followed by a number:
//! `G1 X10.5 Y-3 F600` is four words. This module only splits text into words. It does NOT
//! know what any word means; that's the interpreter's job. Keeping the two apart keeps both small.
//!
//! Things real G-code files contain that we must survive:
//! * no spaces at all:            `G1X10Y-5.5`
//! * lowercase:                   `g1 x10`
//! * comments:                    `G0 X1 (rapid to start) Y2 ; the rest of the line`
//! * line numbers:                `N120 G1 X5`
//! * numbers like `.5`, `-.25`, `5.`, `+3`
//! * fractional codes:            `G92.1`
//! * `%` program start/end markers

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
    UnexpectedChar(char),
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
            ParseErrorKind::UnexpectedChar(c) => write!(f, "unexpected character `{c}`"),
            ParseErrorKind::MissingNumber(l) => write!(f, "letter `{l}` has no number after it"),
            ParseErrorKind::BadNumber(s) => write!(f, "`{s}` is not a valid number"),
            ParseErrorKind::UnclosedComment => write!(f, "comment `(` is never closed with `)`"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Parse one line. Returns `Ok(None)` for lines with no words (blank / comment only).
pub fn parse_line(line: &str, line_no: usize) -> Result<Option<Block>, ParseError> {
    // G-code is ASCII, but comments may contain anything (e.g. "°" or "µ"), so we work on
    // `char`s rather than bytes. Collecting into a Vec lets us index and peek easily.
    let chars: Vec<char> = line.chars().collect();
    let err = |kind| ParseError { line_no, kind };

    let mut words = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            ' ' | '\t' | '\r' | '\n' | '%' => i += 1,

            // `;` comment: ignore the rest of the line.
            ';' => break,

            // `( ... )` comment: skip to the closing parenthesis.
            '(' => match chars[i..].iter().position(|&c| c == ')') {
                Some(offset) => i += offset + 1,
                None => return Err(err(ParseErrorKind::UnclosedComment)),
            },

            c if c.is_ascii_alphabetic() => {
                let letter = c.to_ascii_uppercase();
                i += 1;
                // Be forgiving: allow `X 10` (space between letter and number).
                while i < chars.len() && (chars[i] == ' ' || chars[i] == '\t') {
                    i += 1;
                }
                // Grab the longest run that could be a number: [+-]? [0-9.]*
                let start = i;
                if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
                    i += 1;
                }
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let text: String = chars[start..i].iter().collect();
                if !text.chars().any(|c| c.is_ascii_digit()) && !text.contains('.') {
                    return Err(err(ParseErrorKind::MissingNumber(letter)));
                }
                let value: f64 = text
                    .parse()
                    .map_err(|_| err(ParseErrorKind::BadNumber(text.clone())))?;

                // Line numbers (N) carry no meaning for the machine; drop them here.
                if letter != 'N' {
                    words.push(Word { letter, value });
                }
            }

            other => return Err(err(ParseErrorKind::UnexpectedChar(other))),
        }
    }

    if words.is_empty() {
        Ok(None)
    } else {
        Ok(Some(Block { line_no, words }))
    }
}

/// Parse a whole file. Stops at the first error.
pub fn parse_program(text: &str) -> Result<Vec<Block>, ParseError> {
    let mut blocks = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        if let Some(block) = parse_line(line, idx + 1)? {
            blocks.push(block);
        }
    }
    Ok(blocks)
}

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
        assert_eq!(e.kind, ParseErrorKind::UnexpectedChar('#'));
    }

    #[test]
    fn program_skips_blank_lines_and_numbers_lines_from_one() {
        let blocks = parse_program("G21\n\n(comment)\nG0 X1\n").unwrap();
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].line_no, 1);
        assert_eq!(blocks[1].line_no, 4);
    }
}
