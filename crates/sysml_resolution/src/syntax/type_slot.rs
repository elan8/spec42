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
    let operator = |token: &Token| match token.kind {
        Kind::Operator => Some(&text[token.start..token.end]),
        Kind::Name => None,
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
        // The cursor is past a whole name: nothing is being typed.
        Some((last, _))
            if last.kind == Kind::Name && !ends_in_relation && last.end < text.len() =>
        {
            return None
        }
        // A conjugated port type's `~` is not part of the name typed.
        Some((last, rest)) if last.kind == Kind::Name && !ends_in_relation => {
            (text[last.start..last.end].trim_start_matches('~'), rest)
        }
        _ => (&text[text.len()..], tokens.as_slice()),
    };
    let rest = match rest {
        // `: ~` before anything is typed.
        [rest @ .., last] if operator(last) == Some("~") => rest,
        rest => rest,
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
    let words = declaration_words(text, head);
    // The declaration is the shortest run of words before the operator that reads as one:
    // modifiers, its keyword, `def`, and at most its name. Anything before it, such as an earlier
    // declaration left without its `;` or an annotation, is not part of it.
    (0..words.len()).find_map(|start| {
        let mut words = words[start..].iter().copied();
        let mut keyword = words.find(|word| !MODIFIERS.contains(word))?;
        if !super::is_reserved_keyword(keyword) {
            return None;
        }
        let mut words = words.peekable();
        if keyword == "use" && words.peek() == Some(&"case") {
            words.next();
            let start = keyword.as_ptr() as usize - text.as_ptr() as usize;
            keyword = &text[start..start + text[start..].find("case")? + "case".len()];
        }
        let definition = words.peek() == Some(&"def");
        if definition {
            words.next();
        }
        // At most the declared name, which is not a keyword.
        match (words.next(), words.next()) {
            (None, _) => {}
            (Some(name), None) if !super::is_reserved_keyword(name) => {}
            _ => return None,
        }
        Some(SyntaxTypeSlot {
            keyword,
            definition,
            relation,
            prefix,
        })
    })
}

/// The words that end at the operator, in order: names, past a `<short name>` and a `[...]`
/// multiplicity, back to the first other operator.
fn declaration_words<'t>(text: &'t str, head: &[Token]) -> Vec<&'t str> {
    let mut words = Vec::new();
    let mut index = head.len();
    while index > 0 {
        let token = head[index - 1];
        let spelled = &text[token.start..token.end];
        match token.kind {
            Kind::Name => {
                words.push(spelled);
                index -= 1;
            }
            Kind::Operator if spelled == ">" || spelled == "]" => {
                let open = if spelled == ">" { "<" } else { "[" };
                let Some(at) = head[..index - 1].iter().rposition(|token| {
                    token.kind == Kind::Operator && &text[token.start..token.end] == open
                }) else {
                    break;
                };
                index = at;
            }
            Kind::Operator => break,
        }
    }
    words.reverse();
    words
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
/// `;`, `{` or `}` outside comments, strings and quoted names. Read byte by byte: every byte of a
/// non-ASCII character counts as part of a name.
fn statement_tokens(text: &str) -> Vec<Token> {
    let bytes = text.as_bytes();
    let name_byte =
        |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'~') || byte >= 0x80;
    let mut line = 0;
    let mut tokens: Vec<Token> = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        let next = bytes.get(index + 1).copied();
        let start = index;
        match byte {
            b'/' if next == Some(b'/') => {
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'/' if next == Some(b'*') => {
                index += 2;
                while index < bytes.len()
                    && !(bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/'))
                {
                    line += usize::from(bytes[index] == b'\n');
                    index += 1;
                }
                index += 2;
            }
            b'"' => {
                index += 1;
                while index < bytes.len() && bytes[index] != b'"' {
                    line += usize::from(bytes[index] == b'\n');
                    index += if bytes[index] == b'\\' { 2 } else { 1 };
                }
                index += 1;
            }
            b';' | b'{' | b'}' => {
                tokens.clear();
                index += 1;
            }
            b':' | b'>' => {
                while index < bytes.len() && matches!(bytes[index], b':' | b'>') {
                    index += 1;
                }
                // `::` continues a qualified name; any other run is an operator.
                if &bytes[start..index] == b"::" {
                    if let Some(name) = tokens.last_mut().filter(|token| token.kind == Kind::Name) {
                        name.end = index;
                        continue;
                    }
                }
                tokens.push(Token {
                    kind: Kind::Operator,
                    start,
                    end: index,
                    line,
                });
            }
            b'\'' => {
                index += 1;
                while index < bytes.len() && bytes[index] != b'\'' {
                    index += if bytes[index] == b'\\' { 2 } else { 1 };
                }
                index = (index + 1).min(bytes.len());
                push_name(&mut tokens, text, start, index, line);
            }
            byte if name_byte(byte) => {
                while index < bytes.len() && name_byte(bytes[index]) {
                    index += 1;
                }
                push_name(&mut tokens, text, start, index, line);
            }
            b'\n' => {
                line += 1;
                index += 1;
            }
            byte if byte.is_ascii_whitespace() => index += 1,
            _ => {
                index += 1;
                tokens.push(Token {
                    kind: Kind::Operator,
                    start,
                    end: index,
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
        case("port p : ~Sh", "port", false, Typing, "Sh");
        case("part <w1> wheel : Wh", "part", false, Typing, "Wh");
        case("part wheels[4] : Wh", "part", false, Typing, "Wh");
        case("part räder : Rä", "part", false, Typing, "Rä");
        // An earlier declaration left without its `;`, a doc comment or an annotation before the
        // declaration is not part of it.
        case(
            "attribute mass : Real\n    part wheel : W",
            "part",
            false,
            Typing,
            "W",
        );
        case(
            "doc /* about */\n    part wheel : W",
            "part",
            false,
            Typing,
            "W",
        );
        case("#Safety part x : ", "part", false, Typing, "");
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
            // The cursor is past a whole name.
            "part wheel : Wheel ",
            "part wheel : Wheel\n",
        ] {
            assert_eq!(slot(text), None, "{text}");
        }
    }
}
