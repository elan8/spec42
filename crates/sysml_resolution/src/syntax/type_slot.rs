//! The type position being typed: what a declaration is typed by, specializes or redefines.
//!
//! Completion asks this of text the user is still writing (`part wheel : Wh`), which the parser
//! has not seen whole, so the answer is lexical: the statement in progress is read back from the
//! cursor to its start, past comments, strings and quoted names, across line breaks, and past the
//! modifiers that may precede its keyword.

/// What the slot names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxTypeRelation {
    /// `:`, `typed by` or `defined by`: the declaration's type.
    Typing,
    /// `:>`, `subsets` or `specializes`: a more general element of the same kind.
    Specialization,
    /// `:>>` or `redefines`: an inherited feature the declaration redefines.
    Redefinition,
}

/// A type position at the cursor; its text is borrowed from the text it was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxTypeSlot<'t> {
    /// The declaration keyword as written: `part`, `port`, `use case`, ...
    pub keyword: &'t str,
    /// Whether the declaration is a definition (`part def`).
    pub definition: bool,
    pub relation: SyntaxTypeRelation,
    /// The name typed so far after the operator, qualifier included, as written (`Lib::Wh`).
    pub prefix: &'t str,
}

/// Words that may stand before a declaration's keyword without being it.
const MODIFIERS: &[&str] = &[
    "private",
    "public",
    "protected",
    "abstract",
    "variation",
    "individual",
    "ref",
    "readonly",
    "derived",
    "end",
    "in",
    "out",
    "inout",
    "constant",
    "nonunique",
    "ordered",
    "snapshot",
    "timeslice",
];

/// The type position the cursor at byte `offset` of `text` is in, if it is in one.
pub fn type_slot_before(text: &str, offset: usize) -> Option<SyntaxTypeSlot<'_>> {
    let text = text.get(..offset)?;
    let tokens = statement_tokens(text);
    let word = |token: &Token| match token.kind {
        Kind::Name => Some(&text[token.start..token.end]),
        Kind::Operator => None,
    };
    // A name typed on a later line than the operator before it starts a new statement: the
    // declaration above was left without its type.
    if let [.., operator, name] = tokens.as_slice() {
        if operator.kind == Kind::Operator && name.kind == Kind::Name && name.line > operator.line {
            return None;
        }
    }
    // A statement that ends in its relation word has typed nothing after it yet.
    let ends_in_relation = match tokens.as_slice() {
        [.., last] if matches!(word(last), Some("redefines" | "subsets" | "specializes")) => true,
        [.., first, last] => {
            word(last) == Some("by") && matches!(word(first), Some("typed" | "defined"))
        }
        _ => false,
    };
    let (prefix, rest) = match tokens.split_last() {
        Some((last, rest)) if last.kind == Kind::Name && !ends_in_relation => {
            (&text[last.start..last.end], rest)
        }
        _ => (&text[text.len()..], tokens.as_slice()),
    };
    let operator = |token: &Token| match token.kind {
        Kind::Operator => Some(&text[token.start..token.end]),
        Kind::Name => None,
    };
    let (relation, head) = match rest {
        [head @ .., last] if operator(last).is_some() => (
            match operator(last) {
                Some(":") => SyntaxTypeRelation::Typing,
                Some(":>") => SyntaxTypeRelation::Specialization,
                Some(":>>") => SyntaxTypeRelation::Redefinition,
                _ => return None,
            },
            head,
        ),
        [head @ .., first, second]
            if matches!(
                (word(first), word(second)),
                (Some("typed" | "defined"), Some("by"))
            ) =>
        {
            (SyntaxTypeRelation::Typing, head)
        }
        [head @ .., last] => (
            match word(last) {
                Some("subsets" | "specializes") => SyntaxTypeRelation::Specialization,
                Some("redefines") => SyntaxTypeRelation::Redefinition,
                _ => return None,
            },
            head,
        ),
        _ => return None,
    };
    let words = head
        .iter()
        .map_while(|token| (token.kind == Kind::Name).then_some(token))
        .collect::<Vec<_>>();
    let start = words
        .iter()
        .position(|token| !MODIFIERS.contains(&&text[token.start..token.end]))?;
    let first = words[start];
    let mut keyword = &text[first.start..first.end];
    if !super::is_reserved_keyword(keyword) {
        return None;
    }
    let mut next = start + 1;
    if keyword == "use" && words.get(next).and_then(|token| word(token)) == Some("case") {
        keyword = &text[first.start..words[next].end];
        next += 1;
    }
    let definition = words.get(next).and_then(|token| word(token)) == Some("def");
    Some(SyntaxTypeSlot {
        keyword,
        definition,
        relation,
        prefix,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A name, qualified or not, or a keyword; quoted names keep their quotes.
    Name,
    Operator,
}

#[derive(Debug, Clone, Copy)]
struct Token {
    kind: Kind,
    /// Byte range in the text; a qualified name spans all its segments.
    start: usize,
    end: usize,
    line: usize,
}

/// The code tokens of the statement that ends at the end of `text`: everything after its last
/// `;`, `{` or `}` outside comments, strings and quoted names.
fn statement_tokens(text: &str) -> Vec<Token> {
    let chars = text.char_indices().collect::<Vec<_>>();
    let at = |index: usize| chars.get(index).map_or(text.len(), |(at, _)| *at);
    let mut line = 0;
    let mut tokens: Vec<Token> = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let (_, ch) = chars[index];
        let next = chars.get(index + 1).map(|(_, ch)| *ch);
        let start = index;
        match ch {
            '/' if next == Some('/') => {
                while index < chars.len() && chars[index].1 != '\n' {
                    index += 1;
                }
            }
            '/' if next == Some('*') => {
                index += 2;
                while index < chars.len()
                    && !(chars[index].1 == '*'
                        && chars.get(index + 1).map(|(_, c)| *c) == Some('/'))
                {
                    line += usize::from(chars[index].1 == '\n');
                    index += 1;
                }
                index += 2;
            }
            '"' => {
                index += 1;
                while index < chars.len() && chars[index].1 != '"' {
                    line += usize::from(chars[index].1 == '\n');
                    index += if chars[index].1 == '\\' { 2 } else { 1 };
                }
                index += 1;
            }
            ';' | '{' | '}' => {
                tokens.clear();
                index += 1;
            }
            ':' | '>' => {
                while index < chars.len() && matches!(chars[index].1, ':' | '>') {
                    index += 1;
                }
                // `::` continues a qualified name; any other run is an operator.
                if &text[at(start)..at(index)] == "::" {
                    if let Some(name) = tokens.last_mut().filter(|token| token.kind == Kind::Name) {
                        name.end = at(index);
                        continue;
                    }
                }
                tokens.push(Token {
                    kind: Kind::Operator,
                    start: at(start),
                    end: at(index),
                    line,
                });
            }
            '\'' => {
                index += 1;
                while index < chars.len() && chars[index].1 != '\'' {
                    index += if chars[index].1 == '\\' { 2 } else { 1 };
                }
                index += 1;
                push_name(&mut tokens, text, at(start), at(index), line);
            }
            ch if ch.is_alphanumeric() || ch == '_' || ch == '~' => {
                while index < chars.len()
                    && (chars[index].1.is_alphanumeric() || matches!(chars[index].1, '_' | '~'))
                {
                    index += 1;
                }
                push_name(&mut tokens, text, at(start), at(index), line);
            }
            '\n' => {
                line += 1;
                index += 1;
            }
            ch if ch.is_whitespace() => index += 1,
            _ => {
                index += 1;
                tokens.push(Token {
                    kind: Kind::Operator,
                    start: at(start),
                    end: at(index),
                    line,
                });
            }
        }
    }
    tokens
}

/// A name continues the qualified name before it when that ends with `::`.
fn push_name(tokens: &mut Vec<Token>, text: &str, start: usize, end: usize, line: usize) {
    if let Some(qualified) = tokens.last_mut() {
        if qualified.kind == Kind::Name && text[qualified.start..qualified.end].ends_with("::") {
            qualified.end = end;
            return;
        }
    }
    tokens.push(Token {
        kind: Kind::Name,
        start,
        end,
        line,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(text: &str) -> Option<(String, bool, SyntaxTypeRelation, String)> {
        type_slot_before(text, text.len()).map(|slot| {
            (
                slot.keyword.to_owned(),
                slot.definition,
                slot.relation,
                slot.prefix.to_owned(),
            )
        })
    }

    #[test]
    fn a_typed_usage_names_its_keyword_past_modifiers_and_lines() {
        use SyntaxTypeRelation::*;
        let case = |text: &str, keyword: &str, definition, relation, prefix: &str| {
            assert_eq!(
                slot(text),
                Some((keyword.into(), definition, relation, prefix.into())),
                "{text}"
            );
        };
        case("part wheel : ", "part", false, Typing, "");
        case("package P { part wheel :Wh", "part", false, Typing, "Wh");
        case(
            "abstract ref part wheel : Lib::Wh",
            "part",
            false,
            Typing,
            "Lib::Wh",
        );
        case("in attribute mass :", "attribute", false, Typing, "");
        case("action drive\n    : Dr", "action", false, Typing, "Dr");
        case("use case drive : ", "use case", false, Typing, "");
        case("part def Car :> Veh", "part", true, Specialization, "Veh");
        case("part front :>> wheel", "part", false, Redefinition, "wheel");
        case("part front redefines ", "part", false, Redefinition, "");
        case("port p /* : X */ : ", "port", false, Typing, "");
        case("item cargo typed by ", "item", false, Typing, "");
        case("part 'big wheel' : ", "part", false, Typing, "");
    }

    #[test]
    fn other_positions_are_not_type_slots() {
        for text in [
            "part wheel",
            "part wheel : Wheel;",
            "import Lib::",
            "// part wheel : ",
            "attribute name = \"a : ",
            // A declaration without a keyword names no kind to offer.
            "x : ",
            // The declaration above was left without a type; this line starts another.
            "part vehicle:\n    pa",
        ] {
            assert_eq!(slot(text), None, "{text}");
        }
    }
}
