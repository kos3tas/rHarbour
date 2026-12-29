//! Regular expressions with the syntax of PCRE that xHarbour links
//! (`source/rtl/pcre`), as an engine of rHarbour's own. It works on bytes
//! and looks for the leftmost match by backtracking, so alternatives,
//! greedy and lazy repeats, groups, back references and look-around behave
//! as Perl programs expect.
//!
//! A pattern is parsed to a tree, the tree is compiled to a small program
//! and [`Regex::find`] runs it. The backtracking stack lives on the heap,
//! and the number of steps is limited as in PCRE (`MATCH_LIMIT`): a
//! pattern that explodes finds nothing.
//!
//! Not supported (the pattern is refused): recursion `(?R)`, `(?1)`,
//! conditional groups `(?(1)…)`, callouts, `(*VERB)` and Unicode properties
//! `\p{…}`.

use std::cell::Cell;
use std::collections::HashMap;

/// Steps after which a search gives up.
const MATCH_LIMIT: u64 = 10_000_000;
/// Largest compiled program, against `(((a{999}){999}){999})`.
const PROGRAM_LIMIT: usize = 200_000;
/// Deepest nesting of groups in a pattern.
const DEPTH_LIMIT: u32 = 200;

/// Options given next to the pattern.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Flags {
    /// `(?i)`: ASCII letters without case, as the C locale of PCRE.
    pub ignore_case: bool,
    /// `(?m)`: `^` and `$` match at every line (`lNewLine`).
    pub multi_line: bool,
}

/// Start and end of a group, `None` when it took no part in the match.
pub type Span = Option<(usize, usize)>;

type Set = Box<[bool; 256]>;

#[derive(Clone, Copy)]
struct Mode {
    ignore_case: bool,
    multi_line: bool,
    dot_all: bool,
    extended: bool,
    ungreedy: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Greed {
    Greedy,
    Lazy,
    Possessive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Assert {
    TextStart,
    LineStart,
    /// `\Z` and `$`: at the end or before the last line feed.
    TextEnd,
    /// `\z`.
    VeryEnd,
    LineEnd,
    Word,
    NotWord,
}

enum Node {
    Empty,
    Set(Set),
    Assert(Assert),
    Seq(Vec<Node>),
    Alt(Vec<Node>),
    Group(usize, Box<Node>),
    Repeat { node: Box<Node>, min: u32, max: Option<u32>, greed: Greed },
    BackRef { group: usize, ignore_case: bool },
    Atomic(Box<Node>),
    Look { node: Box<Node>, ahead: bool, negative: bool },
}

#[derive(Debug)]
enum Op {
    Set(usize),
    /// `set{min,max}` of a single byte, without a stack entry per byte.
    SetRepeat { set: usize, min: usize, max: usize, greed: GreedOp },
    Assert(Assert),
    /// Tries the first address, on failure the second one.
    Split(usize, usize),
    Jump(usize),
    Save(usize),
    BackRef { group: usize, ignore_case: bool },
    /// Remembers the position at the start of a turn of a loop.
    LoopStart(usize),
    /// Goes on after the loop when the turn matched nothing.
    LoopCheck { slot: usize, exit: usize },
    /// Runs the program from the next address to its `Accept` on its own
    /// and goes on at `next`.
    Atomic { next: usize },
    Look { next: usize, negative: bool, behind: Option<usize> },
    Accept,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GreedOp {
    Greedy,
    Lazy,
    Possessive,
}

impl From<Greed> for GreedOp {
    fn from(greed: Greed) -> Self {
        match greed {
            Greed::Greedy => GreedOp::Greedy,
            Greed::Lazy => GreedOp::Lazy,
            Greed::Possessive => GreedOp::Possessive,
        }
    }
}

/// A compiled pattern.
pub struct Regex {
    program: Vec<Op>,
    sets: Vec<Set>,
    groups: usize,
    loops: usize,
    /// Bytes a match can begin with; `None` when it may be empty.
    first: Option<Set>,
}

impl std::fmt::Debug for Regex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Regex").field("program", &self.program).finish()
    }
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C)
}

fn set_of(test: impl Fn(u8) -> bool) -> Set {
    let mut set = Box::new([false; 256]);
    for b in 0..=255u8 {
        set[usize::from(b)] = test(b);
    }
    set
}

fn fold(set: &mut Set) {
    for upper in b'A'..=b'Z' {
        let (u, l) = (usize::from(upper), usize::from(upper.to_ascii_lowercase()));
        let any = set[u] || set[l];
        set[u] = any;
        set[l] = any;
    }
}

/// The class of `\d`, `\w`…, `None` for another letter.
fn class_escape(letter: u8) -> Option<Set> {
    let base: fn(u8) -> bool = match letter.to_ascii_lowercase() {
        b'd' => |b| b.is_ascii_digit(),
        b'w' => is_word,
        b's' => is_space,
        b'h' => |b| matches!(b, b' ' | b'\t' | 0xA0),
        b'v' => |b| matches!(b, b'\n' | 0x0B | 0x0C | b'\r' | 0x85),
        _ => return None,
    };
    let negative = letter.is_ascii_uppercase();
    Some(set_of(|b| base(b) != negative))
}

struct Parser<'a> {
    text: &'a [u8],
    at: usize,
    groups: usize,
    names: HashMap<Vec<u8>, usize>,
    /// Capturing groups of the whole pattern.
    total_groups: usize,
    depth: u32,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn eat(&mut self, text: &[u8]) -> bool {
        let found = self.text[self.at..].starts_with(text);
        if found {
            self.at += text.len();
        }
        found
    }

    fn next(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.at += 1;
        Some(b)
    }

    fn alternatives(&mut self, mode: &mut Mode) -> Option<Node> {
        self.depth += 1;
        if self.depth > DEPTH_LIMIT {
            return None;
        }
        let mut branches = vec![self.sequence(mode)?];
        while self.eat(b"|") {
            branches.push(self.sequence(mode)?);
        }
        self.depth -= 1;
        Some(if branches.len() == 1 { branches.pop()? } else { Node::Alt(branches) })
    }

    fn sequence(&mut self, mode: &mut Mode) -> Option<Node> {
        let mut items: Vec<Node> = Vec::new();
        while let Some(b) = self.peek() {
            if b == b'|' || b == b')' {
                break;
            }
            if mode.extended {
                if is_space(b) {
                    self.at += 1;
                    continue;
                }
                if b == b'#' {
                    while self.next().is_some_and(|c| c != b'\n') {}
                    continue;
                }
            }
            if self.eat(b"\\Q") {
                let rest = &self.text[self.at..];
                let end = rest.windows(2).position(|w| w == b"\\E");
                let quoted = &rest[..end.unwrap_or(rest.len())];
                self.at += quoted.len() + if end.is_some() { 2 } else { 0 };
                for &c in quoted {
                    items.push(literal(c, mode));
                }
                // A repeat after \E belongs to the last character.
                if let Some(last) = items.pop() {
                    items.push(self.repeat(last, mode)?);
                }
                continue;
            }
            if self.eat(b"\\E") {
                continue;
            }
            let Some(atom) = self.atom(mode)? else {
                continue;
            };
            items.push(self.repeat(atom, mode)?);
        }
        Some(match items.len() {
            0 => Node::Empty,
            1 => items.pop()?,
            _ => Node::Seq(items),
        })
    }

    /// `{n}`, `{n,}`, `{n,m}`; anything else in braces is plain text.
    fn braces(&mut self) -> Option<(u32, Option<u32>)> {
        let rest = &self.text[self.at..];
        let end = rest.iter().position(|&b| b == b'}')?;
        let inner = std::str::from_utf8(rest.get(1..end)?).ok()?;
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let (min, max) = match inner.split_once(',') {
            None if digits(inner) => (inner.parse().ok()?, Some(inner.parse().ok()?)),
            Some((min, "")) if digits(min) => (min.parse().ok()?, None),
            Some((min, max)) if digits(min) && digits(max) => (min.parse().ok()?, Some(max.parse().ok()?)),
            _ => return None,
        };
        self.at += end + 1;
        Some((min, max))
    }

    fn repeat(&mut self, mut atom: Node, mode: &Mode) -> Option<Node> {
        loop {
            if mode.extended {
                while self.peek().is_some_and(is_space) {
                    self.at += 1;
                }
            }
            let (min, max) = match self.peek() {
                Some(b'*') => self.simple(0, None),
                Some(b'+') => self.simple(1, None),
                Some(b'?') => self.simple(0, Some(1)),
                Some(b'{') => match self.braces() {
                    Some(range) => range,
                    None => return Some(atom),
                },
                _ => return Some(atom),
            };
            if min > 65_535 || max.is_some_and(|m| m > 65_535 || m < min) {
                return None;
            }
            let greed = if self.eat(b"+") {
                Greed::Possessive
            } else if self.eat(b"?") != mode.ungreedy {
                Greed::Lazy
            } else {
                Greed::Greedy
            };
            atom = Node::Repeat { node: Box::new(atom), min, max, greed };
        }
    }

    /// The range of `*`, `+` or `?`, which it steps over.
    fn simple(&mut self, min: u32, max: Option<u32>) -> (u32, Option<u32>) {
        self.at += 1;
        (min, max)
    }

    /// One item of a pattern; `Some(None)` for a construct that matches
    /// nothing of its own, such as `(?i)`.
    #[allow(clippy::option_option)]
    fn atom(&mut self, mode: &mut Mode) -> Option<Option<Node>> {
        let b = self.next()?;
        Some(Some(match b {
            b'(' => return self.group(mode),
            b'[' => Node::Set(self.class(mode)?),
            b'.' => {
                let dot_all = mode.dot_all;
                Node::Set(set_of(|b| dot_all || b != b'\n'))
            }
            b'^' => Node::Assert(if mode.multi_line { Assert::LineStart } else { Assert::TextStart }),
            b'$' => Node::Assert(if mode.multi_line { Assert::LineEnd } else { Assert::TextEnd }),
            b'*' | b'+' | b'?' => return None,
            b'\\' => self.escape(mode)?,
            _ => literal(b, mode),
        }))
    }

    fn name(&mut self, end: u8) -> Option<Vec<u8>> {
        let start = self.at;
        while self.peek().is_some_and(is_word) {
            self.at += 1;
        }
        let name = self.text[start..self.at].to_vec();
        (!name.is_empty() && !name[0].is_ascii_digit() && self.next() == Some(end)).then_some(name)
    }

    #[allow(clippy::option_option)]
    fn group(&mut self, mode: &mut Mode) -> Option<Option<Node>> {
        let mut inner = *mode;
        let mut capture = None;
        let mut look = None;
        let mut atomic = false;
        if self.peek() == Some(b'*') {
            return None;
        }
        if self.eat(b"?") {
            if self.eat(b"#") {
                while self.next()? != b')' {}
                return Some(None);
            } else if self.eat(b":") {
            } else if self.eat(b"=") {
                look = Some((true, false));
            } else if self.eat(b"!") {
                look = Some((true, true));
            } else if self.eat(b"<=") {
                look = Some((false, false));
            } else if self.eat(b"<!") {
                look = Some((false, true));
            } else if self.eat(b">") {
                atomic = true;
            } else if self.eat(b"P=") {
                let name = self.name(b')')?;
                let group = *self.names.get(&name)?;
                return Some(Some(Node::BackRef { group, ignore_case: mode.ignore_case }));
            } else if self.eat(b"P<") || self.eat(b"<") {
                capture = Some(self.name(b'>')?);
            } else if self.eat(b"'") {
                capture = Some(self.name(b'\'')?);
            } else {
                let mut on = true;
                loop {
                    let flag = match self.next()? {
                        b'-' => {
                            on = false;
                            continue;
                        }
                        b'i' => &mut inner.ignore_case,
                        b'm' => &mut inner.multi_line,
                        b's' => &mut inner.dot_all,
                        b'x' => &mut inner.extended,
                        b'U' => &mut inner.ungreedy,
                        // (?i) holds to the end of the enclosing group.
                        b')' => {
                            *mode = inner;
                            return Some(None);
                        }
                        b':' => break,
                        _ => return None,
                    };
                    *flag = on;
                }
            }
        } else {
            capture = Some(Vec::new());
        }
        let number = capture.map(|name| {
            self.groups += 1;
            if !name.is_empty() {
                self.names.insert(name, self.groups);
            }
            self.groups
        });
        let node = Box::new(self.alternatives(&mut inner)?);
        if self.next() != Some(b')') {
            return None;
        }
        Some(Some(match (number, look) {
            (Some(n), _) => Node::Group(n, node),
            (None, Some((ahead, negative))) => Node::Look { node, ahead, negative },
            (None, None) if atomic => Node::Atomic(node),
            (None, None) => Node::Seq(vec![*node]),
        }))
    }

    /// The byte of an escape that stands for one character, `None` when
    /// the letter means something else.
    fn char_escape(&mut self, letter: u8, in_class: bool) -> Option<u8> {
        let radix = |this: &mut Self, base: u32, most: usize| {
            let mut value = 0u32;
            for _ in 0..most {
                let Some(d) = this.peek().and_then(|b| char::from(b).to_digit(base)) else {
                    break;
                };
                value = value * base + d;
                this.at += 1;
            }
            value
        };
        Some(match letter {
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'f' => 0x0C,
            b'a' => 0x07,
            b'e' => 0x1B,
            b'c' => self.next()?.to_ascii_uppercase() ^ 0x40,
            b'x' => {
                if self.eat(b"{") {
                    let value = radix(self, 16, 8);
                    if !self.eat(b"}") {
                        return None;
                    }
                    u8::try_from(value).ok()?
                } else {
                    radix(self, 16, 2) as u8
                }
            }
            b'0' => radix(self, 8, 2) as u8,
            b'1'..=b'7' if in_class => {
                self.at -= 1;
                radix(self, 8, 3) as u8
            }
            b if b.is_ascii_alphanumeric() => return None,
            b => b,
        })
    }

    fn escape(&mut self, mode: &Mode) -> Option<Node> {
        let letter = self.next()?;
        if let Some(set) = class_escape(letter) {
            return Some(Node::Set(set));
        }
        let back = |group: usize| Node::BackRef { group, ignore_case: mode.ignore_case };
        Some(match letter {
            b'b' => Node::Assert(Assert::Word),
            b'B' => Node::Assert(Assert::NotWord),
            b'A' | b'G' => Node::Assert(Assert::TextStart),
            b'Z' => Node::Assert(Assert::TextEnd),
            b'z' => Node::Assert(Assert::VeryEnd),
            b'N' => Node::Set(set_of(|b| b != b'\n')),
            b'R' => Node::Atomic(Box::new(Node::Alt(vec![
                Node::Seq(vec![literal(b'\r', mode), literal(b'\n', mode)]),
                Node::Set(set_of(|b| matches!(b, b'\n' | 0x0B | 0x0C | b'\r' | 0x85))),
            ]))),
            b'1'..=b'9' => {
                // One digit is a back reference; more digits are one only
                // when there are so many groups, otherwise octal.
                let start = self.at - 1;
                while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                    self.at += 1;
                }
                let number: usize = std::str::from_utf8(&self.text[start..self.at]).ok()?.parse().ok()?;
                if number < 10 || number <= self.total_groups {
                    if number > self.total_groups {
                        return None;
                    }
                    return Some(back(number));
                }
                self.at = start;
                if letter >= b'8' {
                    self.at += 1;
                    return Some(literal(letter, mode));
                }
                self.at += 1;
                literal(self.char_escape(letter, true)?, mode)
            }
            b'g' => {
                let braces = self.eat(b"{");
                let minus = self.eat(b"-");
                let start = self.at;
                while self.peek().is_some_and(is_word) {
                    self.at += 1;
                }
                let word = self.text[start..self.at].to_vec();
                if braces && !self.eat(b"}") {
                    return None;
                }
                let text = std::str::from_utf8(&word).ok()?;
                let group = match text.parse::<usize>() {
                    Ok(n) if minus => (self.groups + 1).checked_sub(n)?,
                    Ok(n) => n,
                    Err(_) => *self.names.get(&word)?,
                };
                if group == 0 || group > self.total_groups {
                    return None;
                }
                back(group)
            }
            b'k' => {
                let end = match self.next()? {
                    b'<' => b'>',
                    b'{' => b'}',
                    b'\'' => b'\'',
                    _ => return None,
                };
                let name = self.name(end)?;
                back(*self.names.get(&name)?)
            }
            _ => literal(self.char_escape(letter, false)?, mode),
        })
    }

    /// `[…]` after its opening bracket.
    fn class(&mut self, mode: &Mode) -> Option<Set> {
        let negative = self.eat(b"^");
        let mut set = Box::new([false; 256]);
        let mut first = true;
        loop {
            let b = self.next()?;
            if b == b']' && !first {
                break;
            }
            first = false;
            if b == b'[' {
                if let Some(named) = self.named_class()? {
                    for (all, one) in set.iter_mut().zip(named.iter()) {
                        *all |= *one;
                    }
                    continue;
                }
            }
            let low = match b {
                b'\\' => match self.class_member(&mut set)? {
                    Some(byte) => byte,
                    None => continue,
                },
                b => b,
            };
            // A range; a `-` before `]` or before a class is a character.
            let mut high = low;
            if self.peek() == Some(b'-') && self.text.get(self.at + 1).is_some_and(|&b| b != b']') {
                self.at += 1;
                let end = match self.next()? {
                    b'\\' => self.class_member(&mut set)?,
                    b => Some(b),
                };
                match end {
                    Some(end) if end >= low => high = end,
                    Some(_) => return None,
                    None => set[usize::from(b'-')] = true,
                }
            }
            for b in low..=high {
                set[usize::from(b)] = true;
            }
        }
        if mode.ignore_case {
            fold(&mut set);
        }
        if negative {
            for b in set.iter_mut() {
                *b = !*b;
            }
        }
        Some(set)
    }

    /// An escape inside of `[…]`: a byte, or a class that is added to the
    /// set.
    #[allow(clippy::option_option)]
    fn class_member(&mut self, set: &mut Set) -> Option<Option<u8>> {
        let letter = self.next()?;
        if let Some(class) = class_escape(letter) {
            for (all, one) in set.iter_mut().zip(class.iter()) {
                *all |= *one;
            }
            return Some(None);
        }
        if letter == b'b' {
            return Some(Some(0x08));
        }
        if letter == b'Q' || letter == b'E' {
            return Some(None);
        }
        self.char_escape(letter, true).map(Some)
    }

    /// `[:alpha:]` after its first bracket; `Some(None)` when the bracket
    /// is a plain character.
    #[allow(clippy::option_option)]
    fn named_class(&mut self) -> Option<Option<Set>> {
        let rest = &self.text[self.at..];
        if rest.first() != Some(&b':') {
            return Some(None);
        }
        let Some(end) = rest.windows(2).position(|w| w == b":]").filter(|&e| e > 0) else {
            return Some(None);
        };
        let mut name = &rest[1..end];
        if !name.iter().all(|&b| b.is_ascii_lowercase() || b == b'^') {
            return Some(None);
        }
        let negative = name.first() == Some(&b'^');
        if negative {
            name = &name[1..];
        }
        let test: fn(u8) -> bool = match name {
            b"alpha" => |b| b.is_ascii_alphabetic(),
            b"digit" => |b| b.is_ascii_digit(),
            b"alnum" => |b| b.is_ascii_alphanumeric(),
            b"upper" => |b| b.is_ascii_uppercase(),
            b"lower" => |b| b.is_ascii_lowercase(),
            b"space" => is_space,
            b"blank" => |b| matches!(b, b' ' | b'\t'),
            b"punct" => |b| b.is_ascii_punctuation(),
            b"cntrl" => |b| b.is_ascii_control(),
            b"graph" => |b| b.is_ascii_graphic(),
            b"print" => |b| b.is_ascii_graphic() || b == b' ',
            b"xdigit" => |b| b.is_ascii_hexdigit(),
            b"word" => is_word,
            b"ascii" => |b| b.is_ascii(),
            _ => return None,
        };
        self.at += end + 2;
        Some(Some(set_of(|b| test(b) != negative)))
    }
}

fn literal(b: u8, mode: &Mode) -> Node {
    let mut set = set_of(|c| c == b);
    if mode.ignore_case {
        fold(&mut set);
    }
    Node::Set(set)
}

/// The number of capturing groups in a pattern, needed before the parser
/// can tell back references from octal codes.
fn count_groups(text: &[u8]) -> usize {
    let mut count = 0;
    let mut i = 0;
    let mut in_class = false;
    while i < text.len() {
        match text[i] {
            b'\\' => i += 1,
            b'[' if !in_class => {
                in_class = true;
                if text.get(i + 1) == Some(&b'^') {
                    i += 1;
                }
                if text.get(i + 1) == Some(&b']') {
                    i += 1;
                }
            }
            b']' => in_class = false,
            b'(' if !in_class => {
                let rest = &text[i + 1..];
                let named = rest.starts_with(b"?P<")
                    || rest.starts_with(b"?'")
                    || rest.starts_with(b"?<") && !matches!(rest.get(2), Some(b'=' | b'!'));
                if rest.first() != Some(&b'?') || named {
                    count += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    count
}

struct Compiler {
    program: Vec<Op>,
    sets: Vec<Set>,
    loops: usize,
}

impl Compiler {
    fn set(&mut self, set: &Set) -> usize {
        if let Some(i) = self.sets.iter().position(|s| s == set) {
            return i;
        }
        self.sets.push(set.clone());
        self.sets.len() - 1
    }

    fn push(&mut self, op: Op) -> Option<usize> {
        if self.program.len() >= PROGRAM_LIMIT {
            return None;
        }
        self.program.push(op);
        Some(self.program.len() - 1)
    }

    fn node(&mut self, node: &Node) -> Option<()> {
        match node {
            Node::Empty => {}
            Node::Set(set) => {
                let set = self.set(set);
                self.push(Op::Set(set))?;
            }
            Node::Assert(assert) => {
                self.push(Op::Assert(*assert))?;
            }
            Node::Seq(items) => {
                for item in items {
                    self.node(item)?;
                }
            }
            Node::Alt(branches) => {
                let mut ends = Vec::new();
                for (i, branch) in branches.iter().enumerate() {
                    if i + 1 == branches.len() {
                        self.node(branch)?;
                        break;
                    }
                    let split = self.push(Op::Split(0, 0))?;
                    self.node(branch)?;
                    ends.push(self.push(Op::Jump(0))?);
                    self.program[split] = Op::Split(split + 1, self.program.len());
                }
                let end = self.program.len();
                for jump in ends {
                    self.program[jump] = Op::Jump(end);
                }
            }
            Node::Group(n, inner) => {
                self.push(Op::Save(2 * n))?;
                self.node(inner)?;
                self.push(Op::Save(2 * n + 1))?;
            }
            Node::BackRef { group, ignore_case } => {
                self.push(Op::BackRef { group: *group, ignore_case: *ignore_case })?;
            }
            Node::Atomic(inner) => self.atomic(inner)?,
            Node::Look { node, ahead, negative } => {
                if *ahead {
                    self.look(node, *negative, None)?;
                } else {
                    // Each alternative has a length of its own.
                    let branches: Vec<&Node> = match &**node {
                        Node::Alt(branches) => branches.iter().collect(),
                        other => vec![other],
                    };
                    if *negative {
                        for branch in branches {
                            let length = fixed_length(branch)?;
                            self.look(branch, true, Some(length))?;
                        }
                    } else {
                        let mut ends = Vec::new();
                        for (i, branch) in branches.iter().enumerate() {
                            let last = i + 1 == branches.len();
                            let split = if last { None } else { Some(self.push(Op::Split(0, 0))?) };
                            self.look(branch, false, Some(fixed_length(branch)?))?;
                            if let Some(split) = split {
                                ends.push(self.push(Op::Jump(0))?);
                                self.program[split] = Op::Split(split + 1, self.program.len());
                            }
                        }
                        let end = self.program.len();
                        for jump in ends {
                            self.program[jump] = Op::Jump(end);
                        }
                    }
                }
            }
            Node::Repeat { node, min, max, greed } => self.repeat(node, *min, *max, *greed)?,
        }
        Some(())
    }

    fn atomic(&mut self, inner: &Node) -> Option<()> {
        let at = self.push(Op::Atomic { next: 0 })?;
        self.node(inner)?;
        self.push(Op::Accept)?;
        self.program[at] = Op::Atomic { next: self.program.len() };
        Some(())
    }

    fn look(&mut self, inner: &Node, negative: bool, behind: Option<usize>) -> Option<()> {
        let at = self.push(Op::Look { next: 0, negative, behind })?;
        self.node(inner)?;
        self.push(Op::Accept)?;
        self.program[at] = Op::Look { next: self.program.len(), negative, behind };
        Some(())
    }

    fn repeat(&mut self, node: &Node, min: u32, max: Option<u32>, greed: Greed) -> Option<()> {
        if let Node::Set(set) = node {
            let set = self.set(set);
            let max = max.map_or(usize::MAX, |m| m as usize);
            self.push(Op::SetRepeat { set, min: min as usize, max, greed: greed.into() })?;
            return Some(());
        }
        if greed == Greed::Possessive {
            let at = self.push(Op::Atomic { next: 0 })?;
            self.repeat(node, min, max, Greed::Greedy)?;
            self.push(Op::Accept)?;
            self.program[at] = Op::Atomic { next: self.program.len() };
            return Some(());
        }
        for _ in 0..min {
            self.node(node)?;
        }
        let split = |first: usize, second: usize| match greed {
            Greed::Lazy => Op::Split(second, first),
            _ => Op::Split(first, second),
        };
        match max {
            None => {
                let slot = self.loops;
                self.loops += 1;
                let top = self.push(Op::Split(0, 0))?;
                self.push(Op::LoopStart(slot))?;
                self.node(node)?;
                let check = self.push(Op::LoopCheck { slot, exit: 0 })?;
                self.push(Op::Jump(top))?;
                let end = self.program.len();
                self.program[top] = split(top + 1, end);
                self.program[check] = Op::LoopCheck { slot, exit: end };
            }
            Some(max) => {
                let mut splits = Vec::new();
                for _ in min..max {
                    splits.push(self.push(Op::Split(0, 0))?);
                    self.node(node)?;
                }
                let end = self.program.len();
                for at in splits {
                    self.program[at] = split(at + 1, end);
                }
            }
        }
        Some(())
    }
}

/// The length of what a node of a look-behind matches; `None` when it
/// varies, which PCRE refuses too.
fn fixed_length(node: &Node) -> Option<usize> {
    match node {
        Node::Empty | Node::Assert(_) | Node::Look { .. } => Some(0),
        Node::Set(_) => Some(1),
        Node::Seq(items) => items.iter().map(fixed_length).sum(),
        Node::Alt(branches) => {
            let mut lengths = branches.iter().map(fixed_length);
            let first = lengths.next()??;
            lengths.all(|l| l == Some(first)).then_some(first)
        }
        Node::Group(_, inner) | Node::Atomic(inner) => fixed_length(inner),
        Node::Repeat { node, min, max, .. } if *max == Some(*min) => Some(fixed_length(node)? * *min as usize),
        Node::Repeat { .. } | Node::BackRef { .. } => None,
    }
}

/// Adds the bytes a node can begin with; true when it can match nothing,
/// so that what follows counts too.
fn first_bytes(node: &Node, set: &mut Set) -> bool {
    match node {
        Node::Set(own) => {
            for (all, one) in set.iter_mut().zip(own.iter()) {
                *all |= *one;
            }
            false
        }
        Node::Seq(items) => items.iter().all(|item| first_bytes(item, set)),
        Node::Alt(branches) => branches.iter().fold(false, |empty, branch| first_bytes(branch, set) | empty),
        Node::Group(_, inner) | Node::Atomic(inner) => first_bytes(inner, set),
        Node::Repeat { node, min, .. } => first_bytes(node, set) || *min == 0,
        Node::Empty | Node::Assert(_) | Node::Look { .. } => true,
        Node::BackRef { .. } => {
            set.fill(true);
            true
        }
    }
}

/// What to undo or try next when a path fails.
enum Back {
    Goto { op: usize, at: usize },
    /// A greedy repeat may give up bytes down to `low`.
    Fewer { op: usize, low: usize, at: usize },
    /// A lazy repeat may take more bytes, at most to `high`.
    More { op: usize, set: usize, at: usize, high: usize },
    Group { slot: usize, old: Option<usize> },
    Loop { slot: usize, old: usize },
}

struct Run<'a> {
    regex: &'a Regex,
    text: &'a [u8],
    slots: Vec<Option<usize>>,
    loops: Vec<usize>,
    steps: &'a Cell<u64>,
}

impl Run<'_> {
    fn assert(&self, assert: Assert, at: usize) -> bool {
        let text = self.text;
        let boundary = || {
            let before = at > 0 && is_word(text[at - 1]);
            let after = at < text.len() && is_word(text[at]);
            before != after
        };
        match assert {
            Assert::TextStart => at == 0,
            Assert::LineStart => at == 0 || text[at - 1] == b'\n' && at < text.len(),
            Assert::TextEnd => at == text.len() || at + 1 == text.len() && text[at] == b'\n',
            Assert::VeryEnd => at == text.len(),
            Assert::LineEnd => at == text.len() || text[at] == b'\n',
            Assert::Word => boundary(),
            Assert::NotWord => !boundary(),
        }
    }

    /// Runs from `op` at `at` to `Accept`; the end of the match. The
    /// groups keep their values only after a success.
    fn run(&mut self, mut op: usize, mut at: usize) -> Option<usize> {
        let regex = self.regex;
        let text = self.text;
        let mut stack: Vec<Back> = Vec::new();
        loop {
            let steps = self.steps.get() + 1;
            self.steps.set(steps);
            let ok = steps < MATCH_LIMIT
                && match &regex.program[op] {
                    Op::Set(set) => {
                        let hit = at < text.len() && regex.sets[*set][usize::from(text[at])];
                        at += 1;
                        op += 1;
                        hit
                    }
                    Op::SetRepeat { set, min, max, greed } => {
                        let test = &regex.sets[*set];
                        let limit = if *greed == GreedOp::Lazy { *min } else { *max };
                        let taken = text[at..]
                            .iter()
                            .take(limit)
                            .take_while(|&&b| test[usize::from(b)])
                            .count();
                        let hit = taken >= *min;
                        op += 1;
                        if hit {
                            match greed {
                                GreedOp::Greedy if taken > *min => {
                                    stack.push(Back::Fewer { op, low: at + min, at: at + taken });
                                }
                                GreedOp::Lazy => {
                                    let high = max.checked_add(at).unwrap_or(usize::MAX);
                                    stack.push(Back::More { op, set: *set, at: at + taken, high });
                                }
                                _ => {}
                            }
                            at += taken;
                        }
                        hit
                    }
                    Op::Assert(assert) => {
                        op += 1;
                        self.assert(*assert, at)
                    }
                    Op::Split(first, second) => {
                        stack.push(Back::Goto { op: *second, at });
                        op = *first;
                        true
                    }
                    Op::Jump(to) => {
                        op = *to;
                        true
                    }
                    Op::Save(slot) => {
                        stack.push(Back::Group { slot: *slot, old: self.slots[*slot] });
                        self.slots[*slot] = Some(at);
                        op += 1;
                        true
                    }
                    Op::BackRef { group, ignore_case } => {
                        op += 1;
                        match (self.slots[2 * group], self.slots[2 * group + 1]) {
                            (Some(start), Some(end)) if start <= end => {
                                let wanted = &text[start..end];
                                let hit = text.get(at..at + wanted.len()).is_some_and(|found| {
                                    if *ignore_case {
                                        found.eq_ignore_ascii_case(wanted)
                                    } else {
                                        found == wanted
                                    }
                                });
                                at += wanted.len();
                                hit
                            }
                            _ => false,
                        }
                    }
                    Op::LoopStart(slot) => {
                        stack.push(Back::Loop { slot: *slot, old: self.loops[*slot] });
                        self.loops[*slot] = at;
                        op += 1;
                        true
                    }
                    Op::LoopCheck { slot, exit } => {
                        op = if self.loops[*slot] == at { *exit } else { op + 1 };
                        true
                    }
                    Op::Atomic { next } => {
                        let before = self.slots.clone();
                        match self.run(op + 1, at) {
                            Some(end) => {
                                self.keep(before, &mut stack);
                                at = end;
                                op = *next;
                                true
                            }
                            None => false,
                        }
                    }
                    Op::Look { next, negative, behind } => {
                        let start = at.checked_sub(behind.unwrap_or(0));
                        let before = self.slots.clone();
                        let found = start.and_then(|start| self.run(op + 1, start)).is_some();
                        if *negative {
                            self.slots = before;
                        } else {
                            self.keep(before, &mut stack);
                        }
                        op = *next;
                        found != *negative
                    }
                    Op::Accept => return Some(at),
                };
            if ok {
                continue;
            }
            // Back to the last choice.
            loop {
                if self.steps.get() >= MATCH_LIMIT {
                    stack.retain(|b| matches!(b, Back::Group { .. } | Back::Loop { .. }));
                }
                match stack.pop()? {
                    Back::Goto { op: to, at: from } => {
                        op = to;
                        at = from;
                        break;
                    }
                    Back::Fewer { op: to, low, at: high } => {
                        op = to;
                        at = high - 1;
                        if at > low {
                            stack.push(Back::Fewer { op: to, low, at });
                        }
                        break;
                    }
                    Back::More { op: to, set, at: from, high } => {
                        if from < high && from < text.len() && regex.sets[set][usize::from(text[from])] {
                            op = to;
                            at = from + 1;
                            stack.push(Back::More { op: to, set, at, high });
                            break;
                        }
                    }
                    Back::Group { slot, old } => self.slots[slot] = old,
                    Back::Loop { slot, old } => self.loops[slot] = old,
                }
            }
        }
    }

    /// Lets the stack undo what a part run on its own did to the groups.
    fn keep(&self, before: Vec<Option<usize>>, stack: &mut Vec<Back>) {
        for (slot, old) in before.into_iter().enumerate() {
            if old != self.slots[slot] {
                stack.push(Back::Group { slot, old });
            }
        }
    }
}

impl Regex {
    /// Compiles a pattern; `None` when it is wrong.
    pub fn new(pattern: &[u8], flags: Flags) -> Option<Regex> {
        let mut parser = Parser {
            text: pattern,
            at: 0,
            groups: 0,
            names: HashMap::new(),
            total_groups: count_groups(pattern),
            depth: 0,
        };
        let mut mode = Mode {
            ignore_case: flags.ignore_case,
            multi_line: flags.multi_line,
            dot_all: false,
            extended: false,
            ungreedy: false,
        };
        let node = parser.alternatives(&mut mode)?;
        if parser.at < pattern.len() {
            return None;
        }
        let mut compiler = Compiler { program: Vec::new(), sets: Vec::new(), loops: 0 };
        compiler.node(&node)?;
        compiler.push(Op::Accept)?;
        let mut first = Box::new([false; 256]);
        let empty = first_bytes(&node, &mut first);
        Some(Regex {
            program: compiler.program,
            sets: compiler.sets,
            groups: parser.groups,
            loops: compiler.loops,
            first: (!empty).then_some(first),
        })
    }

    /// The leftmost match in `text`: the whole match and the groups.
    pub fn find(&self, text: &[u8]) -> Option<Vec<Span>> {
        let steps = Cell::new(0);
        let mut run = Run {
            regex: self,
            text,
            slots: vec![None; 2 * (self.groups + 1)],
            loops: vec![usize::MAX; self.loops],
            steps: &steps,
        };
        for start in 0..=text.len() {
            if let Some(first) = &self.first {
                if start == text.len() || !first[usize::from(text[start])] {
                    continue;
                }
            }
            if let Some(end) = run.run(0, start) {
                run.slots[0] = Some(start);
                run.slots[1] = Some(end);
                let spans = run.slots.chunks(2).map(|pair| Some((pair[0]?, pair[1]?))).collect();
                return Some(spans);
            }
            if steps.get() >= MATCH_LIMIT {
                return None;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(pattern: &str, text: &str) -> Option<Vec<String>> {
        let regex = Regex::new(pattern.as_bytes(), Flags::default()).unwrap_or_else(|| panic!("bad pattern {pattern}"));
        let spans = regex.find(text.as_bytes())?;
        Some(spans.iter().map(|s| s.map_or("-".to_string(), |(a, b)| text[a..b].to_string())).collect())
    }

    fn check(pattern: &str, text: &str, expected: &[&str]) {
        assert_eq!(found(pattern, text).as_deref(), Some(&expected.iter().map(|s| s.to_string()).collect::<Vec<_>>()[..]), "{pattern} in {text}");
    }

    #[test]
    fn matches() {
        check("(a+)(b)?(c)", "xxaacyy", &["aac", "aa", "-", "c"]);
        check("a|ab", "ab", &["a"]);
        check("a.*b", "a1b2b3", &["a1b2b"]);
        check("a.*?b", "a1b2b3", &["a1b"]);
        check("^(\\d{4})-(\\d\\d)-(\\d{1,2})$", "2026-12-28", &["2026-12-28", "2026", "12", "28"]);
        check("(\\w+) \\1", "the the end", &["the the", "the"]);
        check("(?i)HELLO\\b", "say hello.", &["hello"]);
        check("[[:alpha:]_]+", "12 ab_c", &["ab_c"]);
        check("[^a-c\\d]+", "ab1xyz2", &["xyz"]);
        check("[]a]+", "x]a]", &["]a]"]);
        check("a{2}", "aaa", &["aa"]);
        check("a{,2}", "xa{,2}", &["a{,2}"]);
        check("(?:ab){2,}c", "ababababc", &["ababababc"]);
        check("(a|ab)(c|bcd)(d*)", "abcd", &["abcd", "a", "bcd", ""]);
        check("\\Qa.b\\E+", "xa.bbb", &["a.bbb"]);
        check("(?<year>\\d+)-\\k<year>", "12-12", &["12-12", "12"]);
        check("(?x) a b # comment\n c", "abc", &["abc"]);
        check("\\x41\\101", "xAA", &["AA"]);
    }

    #[test]
    fn looks_around() {
        check("\\d+(?= EUR)", "10 USD 20 EUR", &["20"]);
        check("\\b\\d+\\b(?! USD)", "10 USD 20 EUR", &["20"]);
        check("(?<=\\$)\\d+", "5 $42", &["42"]);
        check("(?<!\\$)\\b\\d+", "$42 17", &["17"]);
        check("(?>a+)b", "aaab", &["aaab"]);
        assert_eq!(found("(?>a+)ab", "aaab"), None);
        assert_eq!(found("a++ab", "aaab"), None);
    }

    #[test]
    fn empty_loops_and_limits() {
        check("(a*)*b", "aab", &["aab", ""]);
        check("(a*)+", "b", &["", ""]);
        check("x*", "aaa", &[""]);
        check("(|a)+", "aaa", &["", ""]);
        // The exponential pattern ends at the limit of steps.
        assert_eq!(found("(a+)+$", &("a".repeat(40) + "!")), None);
        // A long text needs no recursion.
        let long = "ab".repeat(200_000);
        check("^(?:a|b)*$", &long, &[&long]);
    }

    #[test]
    fn lines() {
        let multi = Flags { multi_line: true, ..Flags::default() };
        let regex = Regex::new(b"^b$", multi).unwrap();
        assert_eq!(regex.find(b"a\nb\nc"), Some(vec![Some((2, 3))]));
        assert_eq!(found("^b$", "a\nb\nc"), None);
        check("b$", "ab\n", &["b"]);
        assert_eq!(found("b\\z", "ab\n"), None);
    }

    #[test]
    fn wrong_patterns() {
        for bad in ["(", ")", "a)", "[a", "*a", "a{2,1}", "(?<=a+)b", "\\1", "(?z)", "[z-a]", "(?R)", "[[:foo:]]"] {
            assert!(Regex::new(bad.as_bytes(), Flags::default()).is_none(), "{bad}");
        }
    }
}
