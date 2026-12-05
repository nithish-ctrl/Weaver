use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Word {
    pub letter : char,
    pub value : f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Block {
    pub line_no : usize,
    pub words : Vec<Word>,
}
#[derive(Debug, Clone, PartialEq)]
pub enum ParseErrorKind {
    UnExpectedChar(char),
    MissingNumber(char),
    BadNumber(String),
    UnclosedComment,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub line_no : usize,
    pub kind : ParseErrorKind,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}:", self.line_no)?;
        match &self.kind {
            ParseErrorKind::UnExpectedChar(c) => write!(f, "Unexpected Character '{c}'"),
            ParseErrorKind::MissingNumber(L) => write!(f, "Letter '{L}' has no number after it"),
            ParseErrorKind::BadNumber(s) => write!(f, "'{s}' is not a valid number"),
            ParseErrorKind::UnclosedComment => write!(f, "Comment '(' is never closed with ')'"),
        }
    }
}

impl std::error::Error for ParseError {}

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
        Ok(Some(Block { line_no, words}))
    }
}

pub fn parse_lines(source: &str) -> Result<Vec<Block>, ParseError> {
    let mut blocks = Vec::new();
    for (line_no, line) in source.lines().enumerate(){
        if let Some(block) = parse_line(line, line_no + 1)? {
            blocks.push(block);
        }
    }
    Ok(blocks)
}

fn main() {
    let sample_code = "G1 X2";
    let blocks = parse_lines(sample_code);
    println!("{:?}", blocks);
}
