use std::collections::{HashMap, VecDeque};

use crate::ast::{
    BinaryOperator, BindingKind, Branch, Expression, ExpressionKind, Fail, Field, FieldUpdate,
    ForEach, Function, Handler, Input, ItemType, KeyType, ListEnd, MAX_NESTING_DEPTH, Mark, Name,
    Parameter, Place, Program, Read, Record, RecordId, RecordUse, Stage, Statement, Try, TryBlock,
    TryHeader, Type, Update, Use, ValueType, look_needs_name,
};
use crate::lexer::{Symbol, Token, TokenKind};
use crate::{Diagnostic, Position};

const NOT_OPERAND_PRECEDENCE: u8 = 3;
const COMPARISON_PRECEDENCE: u8 = 4;
const NEGATE_OPERAND_PRECEDENCE: u8 = 7;
const SENTENCE_ITEM: &str = "$item";

#[derive(Clone, Copy, Eq, PartialEq)]
enum BlockKind {
    Function,
    If,
    While,
    For,
    Repeat,
    From,
    Dictionary,
    Record,
    Try,
}

impl BlockKind {
    fn from_label(word: &str) -> Option<Self> {
        match word {
            "function" => Some(Self::Function),
            "if" => Some(Self::If),
            "while" => Some(Self::While),
            "for" => Some(Self::For),
            "repeat" => Some(Self::Repeat),
            "from" => Some(Self::From),
            "dictionary" => Some(Self::Dictionary),
            "record" => Some(Self::Record),
            "try" => Some(Self::Try),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::If => "if",
            Self::While => "while",
            Self::For => "for",
            Self::Repeat => "repeat",
            Self::From => "from",
            Self::Dictionary => "dictionary",
            Self::Record => "record",
            Self::Try => "try",
        }
    }

    fn article(self) -> &'static str {
        match self {
            Self::If => "an",
            Self::Function
            | Self::While
            | Self::For
            | Self::Repeat
            | Self::From
            | Self::Dictionary
            | Self::Record
            | Self::Try => "a",
        }
    }
}

enum BlockEnd {
    End,
    Else,
    ElseIf,
    Otherwise,
}

#[derive(Clone, Copy)]
enum BlockPart {
    Last,
    BeforeElse,
    BeforeOtherwise,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum BlockStyle {
    Compact,
    Sentence,
}

enum Operation {
    Membership,
    Update,
    Binary {
        operator: BinaryOperator,
        precedence: u8,
        words: usize,
    },
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum LayoutRole {
    OpenBody,
    CloseBody,
    CallOpening,
    Negate,
    ItemSeparator,
}

pub(crate) struct LayoutMark {
    pub position: Position,
    pub role: LayoutRole,
}

pub(crate) struct Parser<'a> {
    tokens: VecDeque<Token>,
    last_position: Position,
    in_function: bool,
    uses: Vec<Use>,
    listed_records: HashMap<String, RecordId>,
    first_record: usize,
    record_names: Vec<Name>,
    record_uses: Vec<RecordUse>,
    layout: Option<&'a mut Vec<LayoutMark>>,
}

impl Parser<'_> {
    fn position(&self) -> Position {
        self.tokens
            .front()
            .map(|token| token.position)
            .unwrap_or(self.last_position)
    }

    fn take(&mut self) -> Result<Token, Diagnostic> {
        let token = self
            .tokens
            .pop_front()
            .ok_or_else(|| Diagnostic::syntax(self.last_position, "unexpected end of source"))?;
        self.last_position = token.position;
        Ok(token)
    }

    fn mark(&mut self, position: Position, role: LayoutRole) {
        if let Some(layout) = &mut self.layout {
            layout.push(LayoutMark { position, role });
        }
    }

    fn mark_here(&mut self, role: LayoutRole) {
        self.mark(self.position(), role);
    }

    fn take_call_opening(&mut self) -> Result<(), Diagnostic> {
        self.mark_here(LayoutRole::CallOpening);
        self.take()?;
        Ok(())
    }

    fn front_word(&self) -> Option<&str> {
        match self.tokens.front().map(|token| &token.kind) {
            Some(TokenKind::Word(word)) => Some(word),
            Some(
                TokenKind::Text(_)
                | TokenKind::Integer(_)
                | TokenKind::Symbol(_)
                | TokenKind::Newline
                | TokenKind::EndOfFile,
            )
            | None => None,
        }
    }

    fn at_symbol(&self, expected: Symbol) -> bool {
        matches!(self.tokens.front().map(|token| &token.kind), Some(TokenKind::Symbol(symbol)) if *symbol == expected)
    }

    fn at_word(&self, expected: &str) -> bool {
        self.front_word() == Some(expected)
    }

    fn words_at(&self, offset: usize, expected: &[&str]) -> bool {
        expected.iter().enumerate().all(|(index, expected)| {
            matches!(self.tokens.get(offset + index).map(|token| &token.kind), Some(TokenKind::Word(word)) if word == expected)
        })
    }

    fn next_symbol(&self, expected: Symbol) -> bool {
        matches!(self.tokens.get(1).map(|token| &token.kind), Some(TokenKind::Symbol(symbol)) if *symbol == expected)
    }

    fn at_newline(&self) -> bool {
        matches!(
            self.tokens.front().map(|token| &token.kind),
            Some(TokenKind::Newline)
        )
    }

    fn at_end(&self) -> bool {
        matches!(
            self.tokens.front().map(|token| &token.kind),
            Some(TokenKind::EndOfFile) | None
        )
    }

    fn skip_newlines(&mut self) -> Result<(), Diagnostic> {
        while self.at_newline() {
            self.take()?;
        }
        Ok(())
    }

    fn require_symbol(&mut self, expected: Symbol, message: &str) -> Result<(), Diagnostic> {
        if !self.at_symbol(expected) {
            return Err(Diagnostic::syntax(self.position(), message));
        }
        self.take()?;
        Ok(())
    }

    fn require_word(&mut self, expected: &str, message: &str) -> Result<(), Diagnostic> {
        if !self.at_word(expected) {
            return Err(Diagnostic::syntax(self.position(), message));
        }
        self.take()?;
        Ok(())
    }

    fn finish_line(&mut self, message: &str) -> Result<(), Diagnostic> {
        if self.at_end() {
            return Ok(());
        }
        if !self.at_newline() {
            return Err(Diagnostic::syntax(self.position(), message));
        }
        self.take()?;
        Ok(())
    }

    fn finish_sentence(&mut self) -> Result<(), Diagnostic> {
        self.require_symbol(Symbol::Period, "expected '.' after the sentence")
    }

    fn finish_header(&mut self, style: BlockStyle, message: &str) -> Result<(), Diagnostic> {
        if style == BlockStyle::Sentence {
            self.require_symbol(Symbol::Colon, "expected ':' after the block header")?;
        }
        self.open_body(message)
    }

    fn open_body(&mut self, message: &str) -> Result<(), Diagnostic> {
        self.mark_here(LayoutRole::OpenBody);
        self.finish_line(message)
    }

    fn statement_value(
        &mut self,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Expression, Diagnostic> {
        let value = self.expression(0, depth)?;
        if style == BlockStyle::Sentence {
            self.finish_sentence()?;
        }
        Ok(value)
    }

    fn name(&mut self) -> Result<Name, Diagnostic> {
        let token = self.take()?;
        match token.kind {
            TokenKind::Word(text) if is_reserved(&text) => Err(Diagnostic::syntax(
                token.position,
                format!("'{text}' is a reserved word and cannot name a binding"),
            )),
            TokenKind::Word(text) => Ok(Name {
                text,
                position: token.position,
            }),
            TokenKind::Text(_)
            | TokenKind::Integer(_)
            | TokenKind::Symbol(_)
            | TokenKind::Newline
            | TokenKind::EndOfFile => Err(Diagnostic::syntax(
                token.position,
                "expected a binding name",
            )),
        }
    }

    fn type_name(&mut self) -> Result<Type, Diagnostic> {
        if self.at_word("Dictionary") {
            let (key, value) = self.dictionary_type()?;
            return Ok(Type::Dictionary(key, value));
        }
        Ok(self.value_type()?.kind())
    }

    fn dictionary_type(&mut self) -> Result<(KeyType, ValueType), Diagnostic> {
        self.require_word("Dictionary", "expected 'Dictionary'")?;
        self.require_word("of", "expected 'of' after 'Dictionary'")?;
        let key = match self.front_word() {
            Some("Text") => KeyType::Text,
            Some("Integer") => KeyType::Integer,
            _ => {
                return Err(Diagnostic::syntax(
                    self.position(),
                    "expected Text or Integer as dictionary key type",
                ));
            }
        };
        self.take()?;
        self.require_word("to", "expected 'to' after dictionary key type")?;
        let position = self.position();
        let value = self.value_type()?;
        if let ValueType::Record(record) = value {
            self.note_record(record, Place::Dictionary, position);
        }
        Ok((key, value))
    }

    fn value_type(&mut self) -> Result<ValueType, Diagnostic> {
        let position = self.position();
        let kind = match self.front_word() {
            Some("Integer") => ValueType::Integer,
            Some("Text") => ValueType::Text,
            Some("Boolean") => ValueType::Boolean,
            Some("List") => return Ok(ValueType::List(self.list_type()?)),
            Some(word) if is_record_name(word) => {
                return Ok(ValueType::Record(self.record_reference()?));
            }
            _ => {
                return Err(Diagnostic::syntax(
                    position,
                    "expected a type: Integer, Text, Boolean, List of Integer, or List of Text",
                ));
            }
        };
        self.take()?;
        Ok(kind)
    }

    fn list_type(&mut self) -> Result<ItemType, Diagnostic> {
        self.require_word("List", "expected 'List'")?;
        self.require_word(
            "of",
            "expected 'of' after 'List'; write 'List of Integer' or 'List of Text'",
        )?;
        let item = match self.front_word() {
            Some("Integer") => ItemType::Integer,
            Some("Text") => ItemType::Text,
            Some(word) if is_record_name(word) => {
                let position = self.position();
                let record = self.record_reference()?;
                self.note_record(record, Place::List, position);
                return Ok(ItemType::Record(record));
            }
            _ => {
                return Err(Diagnostic::syntax(
                    self.position(),
                    "expected 'Integer' or 'Text', or a record name, after 'List of'; other list item types are not supported",
                ));
            }
        };
        self.take()?;
        Ok(item)
    }

    fn record_reference(&mut self) -> Result<RecordId, Diagnostic> {
        let name = self.name()?;
        Ok(self.record_id(name))
    }

    fn note_record(&mut self, record: RecordId, place: Place, position: Position) {
        self.record_uses.push(RecordUse {
            record,
            place,
            position,
        });
    }

    fn record_id(&mut self, name: Name) -> RecordId {
        if let Some(listed) = self.listed_records.get(&name.text) {
            return *listed;
        }
        let index = self
            .record_names
            .iter()
            .position(|known| known.text == name.text)
            .unwrap_or_else(|| {
                self.record_names.push(name);
                self.record_names.len() - 1
            });
        RecordId(
            u32::try_from(self.first_record + index)
                .expect("a program names fewer than 2^32 records"),
        )
    }

    fn close(&mut self, kind: BlockKind, opening: Position) -> Result<(), Diagnostic> {
        let end = self.take()?;
        if let Some(label) = self.front_word().and_then(BlockKind::from_label) {
            self.take()?;
            if label != kind {
                return Err(Diagnostic::syntax(
                    end.position,
                    format!(
                        "this 'end {}' closes {} '{}' opened at {}:{}",
                        label.label(),
                        kind.article(),
                        kind.label(),
                        opening.line,
                        opening.column
                    ),
                ));
            }
        }
        Ok(())
    }

    fn unclosed(&self, kind: BlockKind, opening: Position, closing: &str) -> Diagnostic {
        Diagnostic::syntax(
            self.position(),
            format!(
                "expected '{closing}' to close '{}' opened at {}:{}",
                kind.label(),
                opening.line,
                opening.column
            ),
        )
    }

    fn is_collection_start(&self) -> bool {
        self.at_word("from")
            && matches!(
                self.tokens.get(1).map(|token| &token.kind),
                Some(TokenKind::Word(_))
            )
            && matches!(self.tokens.get(2).map(|token| &token.kind), Some(TokenKind::Word(word)) if word == "in")
    }

    fn word_comparison(&self, offset: usize) -> Option<(BinaryOperator, usize)> {
        if !self.words_at(offset, &["is"]) {
            return None;
        }
        let phrases: [(&[&str], BinaryOperator); 6] = [
            (&["not", "equal", "to"], BinaryOperator::NotEqual),
            (&["equal", "to"], BinaryOperator::Equal),
            (&["less", "than"], BinaryOperator::Less),
            (&["at", "most"], BinaryOperator::LessEqual),
            (&["greater", "than"], BinaryOperator::Greater),
            (&["at", "least"], BinaryOperator::GreaterEqual),
        ];
        phrases.into_iter().find_map(|(phrase, operator)| {
            self.words_at(offset + 1, phrase)
                .then_some((operator, phrase.len() + 1))
        })
    }

    fn equality_word(&self) -> Option<(BinaryOperator, usize)> {
        if let Some(comparison) = self.word_comparison(0) {
            return Some(comparison);
        }
        if !self.at_word("is") {
            return None;
        }
        if self.next_word("not") {
            return Some((BinaryOperator::NotEqual, 2));
        }
        Some((BinaryOperator::Equal, 1))
    }

    fn binary_operator(&self) -> Option<(BinaryOperator, u8, usize)> {
        if let Some((operator, words)) = self.equality_word() {
            return Some((operator, COMPARISON_PRECEDENCE, words));
        }
        let (operator, precedence) = match self.tokens.front().map(|token| &token.kind) {
            Some(TokenKind::Symbol(symbol)) => symbol_operator(*symbol),
            Some(TokenKind::Word(word)) => match word.as_str() {
                "or" => Some((BinaryOperator::Or, 1)),
                "and" => Some((BinaryOperator::And, 2)),
                _ => None,
            },
            Some(TokenKind::Text(_) | TokenKind::Integer(_) | TokenKind::Newline)
            | Some(TokenKind::EndOfFile)
            | None => None,
        }?;
        Some((operator, precedence, 1))
    }

    fn require_expression_depth(&self, nesting: usize) -> Result<(), Diagnostic> {
        if nesting >= MAX_NESTING_DEPTH {
            return Err(Diagnostic::syntax(
                self.position(),
                "expression nesting exceeds 128 levels",
            ));
        }
        Ok(())
    }

    fn expression(&mut self, minimum: u8, nesting: usize) -> Result<Expression, Diagnostic> {
        self.require_expression_depth(nesting)?;
        let mut left = self.primary(nesting)?;
        while let Some(operation) = self.next_operation(minimum)? {
            left = self.operation(left, operation, nesting)?;
        }
        Ok(left)
    }

    fn operand(&mut self, minimum: u8, nesting: usize) -> Result<Box<Expression>, Diagnostic> {
        self.expression(minimum, nesting).map(Box::new)
    }

    #[inline(never)]
    fn next_operation(&self, minimum: u8) -> Result<Option<Operation>, Diagnostic> {
        self.reject_retired_symbol()?;
        if minimum <= COMPARISON_PRECEDENCE && self.at_word("has") && self.next_word("key") {
            return Ok(Some(Operation::Membership));
        }
        if minimum == 0 && matches!(self.front_word(), Some("adding" | "changing" | "removing")) {
            return Ok(Some(Operation::Update));
        }
        Ok(self
            .binary_operator()
            .filter(|(_, precedence, _)| *precedence >= minimum)
            .map(|(operator, precedence, words)| Operation::Binary {
                operator,
                precedence,
                words,
            }))
    }

    #[inline(never)]
    fn operation(
        &mut self,
        left: Expression,
        operation: Operation,
        nesting: usize,
    ) -> Result<Expression, Diagnostic> {
        match operation {
            Operation::Membership => self.membership(left, nesting),
            Operation::Update => self.dictionary_update(left, nesting),
            Operation::Binary {
                operator,
                precedence,
                words,
            } => {
                let position = self.binary_position(&left, operator, words)?;
                self.binary(left, operator, position, precedence + 1, nesting + 1)
            }
        }
    }

    #[inline(never)]
    fn binary_position(
        &mut self,
        left: &Expression,
        operator: BinaryOperator,
        words: usize,
    ) -> Result<Position, Diagnostic> {
        let position = self.position();
        for _ in 0..words {
            self.take()?;
        }
        require_unchained(left, operator, position)?;
        Ok(position)
    }

    #[inline(never)]
    fn binary(
        &mut self,
        left: Expression,
        operator: BinaryOperator,
        position: Position,
        minimum: u8,
        nesting: usize,
    ) -> Result<Expression, Diagnostic> {
        let right = self.operand(minimum, nesting)?;
        if matches!(operator, BinaryOperator::Or) {
            require_and_grouping(&left, &right, position)?;
        }
        Expression::new(
            ExpressionKind::Binary {
                left: Box::new(left),
                operator,
                right,
            },
            position,
        )
    }

    fn reject_retired_symbol(&self) -> Result<(), Diagnostic> {
        if let Some(TokenKind::Symbol(symbol @ (Symbol::EqualEqual | Symbol::NotEqual))) =
            self.tokens.front().map(|token| &token.kind)
        {
            return Err(Diagnostic::RetiredComparison {
                position: self.position(),
                negated: *symbol == Symbol::NotEqual,
            });
        }
        if self.at_symbol(Symbol::Slash) {
            return Err(Diagnostic::syntax(
                self.position(),
                "'/' on Integer values would drop the fraction; use quotient(a, b) or remainder(a, b)",
            ));
        }
        if self.at_symbol(Symbol::Percent) {
            return Err(Diagnostic::syntax(
                self.position(),
                "'%' is not an operator; use remainder(a, b)",
            ));
        }
        Ok(())
    }

    #[inline(never)]
    fn integer_division(
        &mut self,
        name: String,
        position: Position,
        nesting: usize,
    ) -> Result<Expression, Diagnostic> {
        self.open_division(&name)?;
        let arguments = self.arguments(nesting)?;
        reject_marks(&name, &arguments)?;
        Expression::new(division(name, arguments, position)?, position)
    }

    #[inline(never)]
    fn open_division(&mut self, name: &str) -> Result<(), Diagnostic> {
        if !self.at_symbol(Symbol::OpenParen) {
            return Err(Diagnostic::syntax(
                self.position(),
                format!("expected '(' after '{name}'; write '{name}(a, b)'"),
            ));
        }
        self.take_call_opening()
    }

    fn next_word(&self, expected: &str) -> bool {
        matches!(self.tokens.get(1).map(|token| &token.kind), Some(TokenKind::Word(word)) if word == expected)
    }

    fn starts_key_form(&self, delimiter: &str, allow_block: bool) -> bool {
        if self.word_comparison(1).is_some() {
            return false;
        }
        if self.next_word("adding") || self.next_word("changing") || self.next_word("removing") {
            match self.tokens.get(2).map(|t| &t.kind) {
                Some(TokenKind::Word(word)) if word == delimiter => return true,
                Some(
                    TokenKind::Word(_)
                    | TokenKind::Text(_)
                    | TokenKind::Integer(_)
                    | TokenKind::Symbol(Symbol::Minus | Symbol::OpenParen),
                ) => return false,
                Some(TokenKind::Symbol(_) | TokenKind::Newline | TokenKind::EndOfFile) | None => {}
            }
        }
        let tokens = self
            .tokens
            .iter()
            .skip(1)
            .skip_while(|token| allow_block && matches!(token.kind, TokenKind::Newline));
        let mut depth = 0;
        for (index, token) in tokens.enumerate() {
            match &token.kind {
                TokenKind::Symbol(symbol)
                    if index == 0
                        && !matches!(
                            symbol,
                            Symbol::Minus | Symbol::OpenParen | Symbol::OpenBracket
                        ) =>
                {
                    return false;
                }
                TokenKind::Word(word) if index == 0 && matches!(word.as_str(), "and" | "or") => {
                    return false;
                }
                TokenKind::Symbol(Symbol::OpenParen | Symbol::OpenBracket) => depth += 1,
                TokenKind::Symbol(Symbol::CloseParen | Symbol::CloseBracket) => {
                    if depth == 0 {
                        return false;
                    }
                    depth -= 1;
                }
                TokenKind::Word(word)
                    if depth == 0
                        && word == "as"
                        && self.words_at(index + 2, &["Dictionary", "of"]) =>
                {
                    return false;
                }
                TokenKind::Word(word) if depth == 0 && word == delimiter && index > 0 => {
                    return true;
                }
                TokenKind::Word(word)
                    if depth == 0
                        && matches!(
                            word.as_str(),
                            "let" | "set" | "var" | "show" | "end" | "to"
                        ) =>
                {
                    return false;
                }
                TokenKind::Newline | TokenKind::Symbol(Symbol::Comma) if depth == 0 => {
                    return false;
                }
                TokenKind::Word(_)
                | TokenKind::Newline
                | TokenKind::Symbol(_)
                | TokenKind::Text(_)
                | TokenKind::Integer(_)
                | TokenKind::EndOfFile => {}
            }
        }
        false
    }

    #[inline(never)]
    fn dictionary(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        let opening = self.take()?.position;
        let multiline = self.at_newline();
        if multiline {
            self.mark_here(LayoutRole::OpenBody);
        }
        self.skip_newlines()?;
        let mut entries = Vec::new();
        loop {
            self.dictionary_entry(&mut entries, nesting + 1)?;
            if self.closes_dictionary(opening, multiline)? {
                return Expression::new(ExpressionKind::Dictionary(entries), opening);
            }
        }
    }

    #[inline(never)]
    fn dictionary_entry(
        &mut self,
        entries: &mut Vec<(Expression, Expression)>,
        nesting: usize,
    ) -> Result<(), Diagnostic> {
        let key = self.expression(0, nesting)?;
        self.require_word("to", "expected 'to' after dictionary key")?;
        let value = self.expression(0, nesting)?;
        entries.push((key, value));
        Ok(())
    }

    #[inline(never)]
    fn closes_dictionary(
        &mut self,
        opening: Position,
        multiline: bool,
    ) -> Result<bool, Diagnostic> {
        if multiline {
            self.finish_line("expected a newline after dictionary entry")?;
            self.skip_newlines()?;
        }
        if self.at_word("end") {
            if multiline {
                self.mark_here(LayoutRole::CloseBody);
            }
            self.close(BlockKind::Dictionary, opening)?;
            return Ok(true);
        }
        if self.at_end() {
            return Err(self.unclosed(BlockKind::Dictionary, opening, "end"));
        }
        if !multiline {
            self.require_symbol(
                Symbol::Comma,
                "expected ',' or 'end' after dictionary entry",
            )?;
        }
        Ok(false)
    }

    #[inline(never)]
    fn membership(&mut self, left: Expression, nesting: usize) -> Result<Expression, Diagnostic> {
        let position = self.take()?.position;
        self.take()?;
        let key = self.operand(5, nesting + 1)?;
        Expression::new(
            ExpressionKind::HasKey {
                source: Box::new(left),
                key,
            },
            position,
        )
    }

    #[inline(never)]
    fn dictionary_update(
        &mut self,
        source: Expression,
        nesting: usize,
    ) -> Result<Expression, Diagnostic> {
        let adding = self.at_word("adding");
        let removing = self.at_word("removing");
        let position = self.take()?.position;
        if removing && let Some(end) = self.list_end() {
            return self.list_removal(source, end, position);
        }
        let key = self.operand(1, nesting + 1)?;
        if adding && !self.at_word("as") {
            return list_append(source, key, position);
        }
        let operation = if removing {
            Update::Remove
        } else {
            self.update_value(adding, nesting + 1)?
        };
        Expression::new(
            ExpressionKind::Update {
                source: Box::new(source),
                key,
                operation,
            },
            position,
        )
    }

    #[inline(never)]
    fn update_value(
        &mut self,
        adding: bool,
        nesting: usize,
    ) -> Result<Update<Expression>, Diagnostic> {
        if adding {
            self.require_word("as", "expected 'as' after the key being added")?;
            return self.operand(1, nesting).map(Update::Add);
        }
        self.require_word("to", "expected 'to' after the key being changed")?;
        self.operand(1, nesting).map(Update::Change)
    }

    #[inline(never)]
    fn list_removal(
        &mut self,
        source: Expression,
        end: ListEnd,
        position: Position,
    ) -> Result<Expression, Diagnostic> {
        self.take()?;
        self.take()?;
        Expression::new(
            ExpressionKind::RemoveEnd {
                source: Box::new(source),
                end,
            },
            position,
        )
    }

    #[inline(never)]
    fn end_item(&mut self, end: ListEnd, nesting: usize) -> Result<Expression, Diagnostic> {
        let position = self.take()?.position;
        self.take()?;
        self.take()?;
        let source = self.list_operand(nesting + 1)?;
        Expression::new(
            ExpressionKind::EndItem {
                end,
                source: Box::new(source),
            },
            position,
        )
    }

    fn list_end(&self) -> Option<ListEnd> {
        if self.words_at(0, &["first", "item"]) {
            Some(ListEnd::First)
        } else if self.words_at(0, &["last", "item"]) {
            Some(ListEnd::Last)
        } else {
            None
        }
    }

    fn primary(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        if let Some(end) = self.list_end()
            && self.words_at(2, &["in"])
        {
            return self.end_item(end, nesting);
        }
        if self.words_at(0, &["length", "of"]) {
            return self.length(nesting);
        }
        if self.words_at(0, &["item", "at", "position"]) {
            return self.indexed_item(nesting);
        }
        if self.at_word("dictionary") && self.starts_key_form("to", true) {
            return self.dictionary(nesting);
        }
        if self.starts_empty_list() {
            return self.empty_list();
        }
        if self.at_word("empty") && self.next_word("Dictionary") {
            return self.empty_dictionary();
        }
        if self.at_word("lookup") && self.starts_key_form("in", false) {
            return self.lookup(nesting);
        }
        if self.is_collection_start() {
            return self.collection(nesting);
        }
        if self.starts_record() {
            return self.record_literal(nesting);
        }
        if self.starts_field() {
            return self.field(nesting);
        }
        if self.starts_try() {
            return self.attempt(nesting);
        }
        self.atom(nesting)
    }

    fn starts_try(&self) -> bool {
        self.at_word("try")
            && matches!(self.tokens.get(1).map(|token| &token.kind), Some(TokenKind::Word(word)) if !continues_after_name(word))
            && matches!(
                self.tokens.get(2).map(|token| &token.kind),
                Some(TokenKind::Symbol(Symbol::OpenParen))
            )
    }

    #[inline(never)]
    fn attempt(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        let position = self.take()?.position;
        let function = self.open_attempt()?;
        let arguments = self.arguments(nesting)?;
        let handler = self.handler(nesting)?;
        Expression::new(
            ExpressionKind::Try(Box::new(Try {
                function,
                arguments,
                handler,
            })),
            position,
        )
    }

    #[inline(never)]
    fn open_attempt(&mut self) -> Result<Name, Diagnostic> {
        let position = self.position();
        let is_call = self.next_symbol(Symbol::OpenParen) && !self.starts_record();
        let Some(name) = self
            .front_word()
            .filter(|word| is_call && (!is_reserved(word) || is_division(word)))
        else {
            return Err(Diagnostic::syntax(
                position,
                "expected a function call after 'try'",
            ));
        };
        let text = name.to_owned();
        self.take()?;
        self.take_call_opening()?;
        Ok(Name { text, position })
    }

    #[inline(never)]
    fn handler(&mut self, nesting: usize) -> Result<Handler, Diagnostic> {
        self.require_word(
            "otherwise",
            "expected 'otherwise' after the 'try' call; give a fallback or write 'otherwise fail'",
        )?;
        if self.at_word("fail") && !self.next_symbol(Symbol::OpenParen) {
            return Ok(Handler::PassOn(self.take()?.position));
        }
        self.operand(NEGATE_OPERAND_PRECEDENCE, nesting + 1)
            .map(Handler::Fallback)
    }

    #[inline(never)]
    fn length(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        let position = self.take()?.position;
        self.take()?;
        let source = self.length_operand(nesting + 1)?;
        Expression::new(ExpressionKind::ListLength(Box::new(source)), position)
    }

    #[inline(never)]
    fn empty_dictionary(&mut self) -> Result<Expression, Diagnostic> {
        let position = self.take()?.position;
        let (key, value) = self.dictionary_type()?;
        Expression::new(ExpressionKind::EmptyDictionary(key, value), position)
    }

    fn starts_record(&self) -> bool {
        if !self.front_word().is_some_and(starts_with_capital)
            || !self.next_symbol(Symbol::OpenParen)
        {
            return false;
        }
        let mut arguments = self
            .tokens
            .iter()
            .skip(2)
            .map(|token| &token.kind)
            .skip_while(|kind| matches!(kind, TokenKind::Newline));
        matches!(arguments.next(), Some(TokenKind::Word(_)))
            && matches!(arguments.next(), Some(TokenKind::Symbol(Symbol::Colon)))
    }

    #[inline(never)]
    fn record_literal(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        let position = self.position();
        let record = self.record_reference()?;
        self.take_call_opening()?;
        self.skip_newlines()?;
        let mut values = Vec::new();
        loop {
            let name = self.field_label()?;
            values.push((name, self.expression(0, nesting + 1)?));
            if self.closes_values("expected ',' or ')' after field value")? {
                return Expression::new(ExpressionKind::Record { record, values }, position);
            }
        }
    }

    #[inline(never)]
    fn field_label(&mut self) -> Result<Name, Diagnostic> {
        if !self.next_symbol(Symbol::Colon) {
            return Err(Diagnostic::syntax(
                self.position(),
                "expected a field name and ':' before the value",
            ));
        }
        let name = self.name()?;
        self.take()?;
        Ok(name)
    }

    #[inline(never)]
    fn closes_values(&mut self, message: &str) -> Result<bool, Diagnostic> {
        self.skip_newlines()?;
        if self.at_symbol(Symbol::CloseParen) {
            self.take()?;
            return Ok(true);
        }
        self.mark_here(LayoutRole::ItemSeparator);
        self.require_symbol(Symbol::Comma, message)?;
        self.skip_newlines()?;
        Ok(false)
    }

    fn starts_field(&self) -> bool {
        self.next_word("of") && self.front_word().is_some_and(|word| !is_reserved(word))
    }

    #[inline(never)]
    fn field(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        let name = self.name()?;
        self.take()?;
        let source = Box::new(self.record_operand(nesting + 1)?);
        let position = name.position;
        Expression::new(ExpressionKind::Field { name, source }, position)
    }

    fn starts_list_read(&self) -> bool {
        self.words_at(0, &["item", "at", "position"])
            || self.list_end().is_some() && self.words_at(2, &["in"])
    }

    fn list_read(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        self.require_expression_depth(nesting)?;
        match self.list_end() {
            Some(end) => self.end_item(end, nesting),
            None => self.indexed_item(nesting),
        }
    }

    fn record_operand(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        if self.starts_list_read() {
            return self.list_read(nesting);
        }
        self.require_expression_depth(nesting)?;
        let is_name = self.front_word().is_some_and(|word| !is_reserved(word))
            && !self.next_symbol(Symbol::OpenParen);
        if !is_name && !self.at_symbol(Symbol::OpenParen) {
            return Err(Diagnostic::syntax(
                self.position(),
                "expected a record name, a list read, or a parenthesized expression after 'of'",
            ));
        }
        self.atom(nesting)
    }

    fn length_operand(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        if self.starts_list_read() {
            return self.list_read(nesting);
        }
        self.list_operand(nesting)
    }

    fn starts_empty_list(&self) -> bool {
        self.words_at(0, &["empty", "List", "of"])
    }

    fn empty_list(&mut self) -> Result<Expression, Diagnostic> {
        let position = self.take()?.position;
        let item = self.list_type()?;
        Expression::new(ExpressionKind::EmptyList(item), position)
    }

    fn list_operand(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        self.require_expression_depth(nesting)?;
        if self.at_symbol(Symbol::OpenBracket) || self.at_symbol(Symbol::OpenParen) {
            return self.atom(nesting);
        }
        if self.starts_empty_list() {
            return self.empty_list();
        }
        if self.starts_field() {
            return self.field(nesting);
        }
        if self.front_word().is_none_or(is_reserved) {
            return Err(Diagnostic::syntax(
                self.position(),
                "expected a list name, list literal, or parenthesized list expression",
            ));
        }
        if self.next_symbol(Symbol::OpenParen) {
            return Err(Diagnostic::syntax(
                self.position(),
                "parenthesize a call used as a list operand",
            ));
        }
        self.atom(nesting)
    }

    #[inline(never)]
    fn indexed_item(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        let position = self.take()?.position;
        self.take()?;
        self.take()?;
        let index = self.operand(0, nesting + 1)?;
        self.require_word("in", "expected 'in' after the list position")?;
        let source = Box::new(self.list_operand(nesting + 1)?);
        Expression::new(ExpressionKind::ListItem { index, source }, position)
    }

    #[inline(never)]
    fn lookup(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        let position = self.take()?.position;
        let key = self.operand(0, nesting + 1)?;
        self.require_word("in", "expected 'in' after lookup key")?;
        let source = self.operand(0, nesting + 1)?;
        self.require_word(
            "otherwise",
            "expected 'otherwise' and a fallback after dictionary",
        )?;
        let fallback = self.operand(NEGATE_OPERAND_PRECEDENCE, nesting + 1)?;
        Expression::new(
            ExpressionKind::Lookup {
                key,
                source,
                fallback,
            },
            position,
        )
    }

    fn atom(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        let Token { kind, position } = self.take()?;
        match kind {
            TokenKind::Text(text) => Expression::new(ExpressionKind::Text(text), position),
            TokenKind::Integer(digits) => integer_literal(&digits, position),
            TokenKind::Word(word) => self.word(word, position, nesting),
            TokenKind::Symbol(Symbol::Minus) => self.negation(position, nesting),
            TokenKind::Symbol(Symbol::OpenParen) => self.grouped(nesting),
            TokenKind::Symbol(Symbol::OpenBracket) => self.list(position, nesting),
            TokenKind::Symbol(_) | TokenKind::Newline | TokenKind::EndOfFile => {
                Err(expected_expression(position))
            }
        }
    }

    #[inline(never)]
    fn word(
        &mut self,
        word: String,
        position: Position,
        nesting: usize,
    ) -> Result<Expression, Diagnostic> {
        match word.as_str() {
            "true" => Expression::new(ExpressionKind::Boolean(true), position),
            "false" => Expression::new(ExpressionKind::Boolean(false), position),
            "not" => self.inversion(position, nesting),
            "quotient" | "remainder" => self.integer_division(word, position, nesting),
            reserved if is_reserved(reserved) => Err(expected_expression(position)),
            _ => self.name_or_call(
                Name {
                    text: word,
                    position,
                },
                nesting,
            ),
        }
    }

    #[inline(never)]
    fn name_or_call(&mut self, name: Name, nesting: usize) -> Result<Expression, Diagnostic> {
        let position = name.position;
        if !self.at_symbol(Symbol::OpenParen) {
            return Expression::new(ExpressionKind::Name(name), position);
        }
        self.take_call_opening()?;
        let arguments = self.arguments(nesting)?;
        Expression::new(ExpressionKind::Call { name, arguments }, position)
    }

    #[inline(never)]
    fn inversion(&mut self, position: Position, nesting: usize) -> Result<Expression, Diagnostic> {
        let operand = self.operand(NOT_OPERAND_PRECEDENCE, nesting + 1)?;
        if operand.is_ungrouped_comparison() {
            return Err(Diagnostic::syntax(
                position,
                "'not' before a comparison needs parentheses; write 'not (...)'",
            ));
        }
        Expression::new(ExpressionKind::Not(operand), position)
    }

    #[inline(never)]
    fn negation(&mut self, position: Position, nesting: usize) -> Result<Expression, Diagnostic> {
        self.mark(position, LayoutRole::Negate);
        if matches!(self.tokens.front().map(|token| &token.kind), Some(TokenKind::Integer(digits)) if digits.trim_start_matches('0') == "9223372036854775808")
        {
            self.take()?;
            return Expression::new(ExpressionKind::Integer(i64::MIN), position);
        }
        let operand = self.operand(NEGATE_OPERAND_PRECEDENCE, nesting + 1)?;
        Expression::new(ExpressionKind::Negate(operand), position)
    }

    #[inline(never)]
    fn grouped(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        self.skip_newlines()?;
        let value = self.expression(0, nesting + 1)?;
        self.skip_newlines()?;
        self.require_symbol(Symbol::CloseParen, "expected ')' to close expression")?;
        Ok(value.into_grouped())
    }

    #[inline(never)]
    fn arguments(&mut self, nesting: usize) -> Result<Vec<Expression>, Diagnostic> {
        let mut arguments = Vec::new();
        self.skip_newlines()?;
        if self.at_symbol(Symbol::CloseParen) {
            self.take()?;
            return Ok(arguments);
        }
        loop {
            if let Some(mark) = self.argument_mark() {
                self.marked_name(mark, &mut arguments)?;
            } else {
                arguments.push(self.expression(0, nesting + 1)?);
            }
            if self.closes_values("expected ',' or ')' after call argument")? {
                return Ok(arguments);
            }
        }
    }

    fn argument_mark(&self) -> Option<Mark> {
        self.front_word()
            .and_then(mark_word)
            .filter(|_| self.value_follows(Self::ends_argument))
    }

    fn value_follows(&self, ends: impl Fn(&Self, usize) -> bool) -> bool {
        match self.tokens.get(1).map(|token| &token.kind) {
            Some(TokenKind::Word(word)) => begins_value(word) || ends(self, 2),
            Some(
                TokenKind::Text(_) | TokenKind::Integer(_) | TokenKind::Symbol(Symbol::OpenBracket),
            ) => true,
            Some(TokenKind::Symbol(_) | TokenKind::Newline | TokenKind::EndOfFile) | None => false,
        }
    }

    fn ends_statement(&self, offset: usize) -> bool {
        matches!(
            self.tokens.get(offset).map(|token| &token.kind),
            Some(TokenKind::Newline | TokenKind::EndOfFile | TokenKind::Symbol(Symbol::Period))
                | None
        )
    }

    #[inline(never)]
    fn handed_value(&mut self, depth: usize, style: BlockStyle) -> Result<Expression, Diagnostic> {
        let gives = self.at_word("give");
        if !(gives || self.at_word("look")) || !self.value_follows(Self::ends_statement) {
            return self.statement_value(depth, style);
        }
        let position = self.take()?.position;
        if self.front_word().is_none_or(is_reserved) || !self.ends_statement(1) {
            return Err(if gives {
                Mark::Give.needs_name(position)
            } else {
                look_needs_name(position)
            });
        }
        let name = self.name()?;
        if style == BlockStyle::Sentence {
            self.finish_sentence()?;
        }
        let kind = if gives {
            ExpressionKind::Marked(Mark::Give, name)
        } else {
            ExpressionKind::Look(name)
        };
        Expression::new(kind, position)
    }

    fn ends_argument(&self, offset: usize) -> bool {
        self.tokens
            .iter()
            .skip(offset)
            .map(|token| &token.kind)
            .find(|kind| !matches!(kind, TokenKind::Newline))
            .is_some_and(|kind| {
                matches!(kind, TokenKind::Symbol(Symbol::Comma | Symbol::CloseParen))
            })
    }

    #[inline(never)]
    fn marked_name(
        &mut self,
        mark: Mark,
        arguments: &mut Vec<Expression>,
    ) -> Result<(), Diagnostic> {
        let position = self.take()?.position;
        if self.front_word().is_none_or(is_reserved) || !self.ends_argument(1) {
            return Err(mark.needs_name(position));
        }
        let name = self.name()?;
        arguments.push(Expression::new(
            ExpressionKind::Marked(mark, name),
            position,
        )?);
        Ok(())
    }

    #[inline(never)]
    fn list(&mut self, position: Position, nesting: usize) -> Result<Expression, Diagnostic> {
        let mut items = Vec::new();
        self.skip_newlines()?;
        let mut closed = self.closes_list()?;
        while !closed {
            items.push(self.expression(0, nesting + 1)?);
            closed = self.finishes_list()?;
        }
        Expression::new(ExpressionKind::List(items), position)
    }

    fn closes_list(&mut self) -> Result<bool, Diagnostic> {
        let closes = self.at_symbol(Symbol::CloseBracket);
        if closes {
            self.take()?;
        }
        Ok(closes)
    }

    #[inline(never)]
    fn finishes_list(&mut self) -> Result<bool, Diagnostic> {
        self.skip_newlines()?;
        if self.closes_list()? {
            return Ok(true);
        }
        if self.at_end() {
            return Err(Diagnostic::syntax(
                self.position(),
                "expected ']' to close list",
            ));
        }
        self.mark_here(LayoutRole::ItemSeparator);
        self.require_symbol(Symbol::Comma, "expected ',' or ']' after list item")?;
        self.skip_newlines()?;
        self.closes_list()
    }

    #[inline(never)]
    fn collection(&mut self, nesting: usize) -> Result<Expression, Diagnostic> {
        let opening = self.take()?.position;
        let item = self.name()?;
        self.require_word("in", "expected 'in' after collection item name")?;
        let source = self.operand(0, nesting + 1)?;
        self.finish_collection_source()?;
        let mut stages = Vec::new();
        while !self.closes_collection(opening)? {
            stages.push(self.collection_stage(nesting + 1)?);
            self.finish_line("expected a newline after collection stage")?;
        }
        Expression::new(
            ExpressionKind::Collection {
                item,
                source,
                stages,
            },
            opening,
        )
    }

    #[inline(never)]
    fn finish_collection_source(&mut self) -> Result<(), Diagnostic> {
        if !self.at_newline() {
            return Err(Diagnostic::syntax(
                self.position(),
                "expected a newline after collection source",
            ));
        }
        self.open_body("expected a newline after collection source")
    }

    #[inline(never)]
    fn closes_collection(&mut self, opening: Position) -> Result<bool, Diagnostic> {
        self.skip_newlines()?;
        if self.at_word("end") {
            self.mark_here(LayoutRole::CloseBody);
            self.close(BlockKind::From, opening)?;
            return Ok(true);
        }
        if self.at_end() {
            return Err(self.unclosed(BlockKind::From, opening, "end"));
        }
        Ok(false)
    }

    #[inline(never)]
    fn collection_stage(&mut self, nesting: usize) -> Result<Stage, Diagnostic> {
        let Token { kind, position } = self.take()?;
        let word = match &kind {
            TokenKind::Word(word) => word.as_str(),
            TokenKind::Text(_)
            | TokenKind::Integer(_)
            | TokenKind::Symbol(_)
            | TokenKind::Newline
            | TokenKind::EndOfFile => "",
        };
        match word {
            "keep" => {
                self.require_word("where", "expected 'where' after 'keep'")?;
                self.expression(0, nesting).map(Stage::Keep)
            }
            "transform" => {
                self.require_word("each", "expected 'each' after 'transform'")?;
                self.expression(0, nesting).map(Stage::Transform)
            }
            "take" => self
                .expression(0, nesting)
                .map(|count| Stage::Take { count, position }),
            "sort" => {
                self.require_word("ascending", "expected 'ascending' after 'sort'")?;
                Ok(Stage::Sort)
            }
            _ => Err(Diagnostic::syntax(
                position,
                "expected a collection stage or 'end'",
            )),
        }
    }

    fn sentence_stage(
        &mut self,
        source_name: &str,
        item_name: &str,
        depth: usize,
    ) -> Result<Stage, Diagnostic> {
        let position = self.position();
        let (operator, right, stage): (_, _, fn(Expression) -> Stage) = match self.front_word() {
            Some("Keep") => {
                self.take()?;
                self.require_word(
                    source_name,
                    &format!("expected '{source_name}' after 'Keep'"),
                )?;
                self.require_word("of", "expected 'of at least' after the list name")?;
                self.require_word("at", "expected 'at least' after 'of'")?;
                self.require_word("least", "expected 'least' after 'at'")?;
                let threshold = self.expression(0, depth + 1)?;
                (BinaryOperator::GreaterEqual, threshold, Stage::Keep)
            }
            Some("Add") => {
                self.take()?;
                let amount = self.expression(0, depth + 1)?;
                self.require_word("to", "expected 'to each' after the amount")?;
                self.require_word("each", "expected 'each' after 'to'")?;
                self.require_word(item_name, &format!("expected '{item_name}' after 'each'"))?;
                (BinaryOperator::Add, amount, Stage::Transform)
            }
            _ => {
                return Err(Diagnostic::syntax(
                    position,
                    "expected a 'Keep' or 'Add' sentence in the 'From' block",
                ));
            }
        };
        self.finish_sentence()?;
        self.finish_line("expected a newline after the sentence")?;
        let left = Expression::new(
            ExpressionKind::Name(Name {
                text: SENTENCE_ITEM.into(),
                position,
            }),
            position,
        )?;
        Ok(stage(Expression::new(
            ExpressionKind::Binary {
                left: Box::new(left),
                operator,
                right: Box::new(right),
            },
            position,
        )?))
    }

    #[inline(never)]
    fn sentence_pipeline(
        &mut self,
        opening: Position,
        depth: usize,
    ) -> Result<Statement, Diagnostic> {
        let source = self.name()?;
        self.require_symbol(Symbol::Colon, "expected ':' after the source name")?;
        self.open_body("expected a newline after the source name")?;

        let item_name = source
            .text
            .strip_suffix('s')
            .filter(|singular| !singular.is_empty())
            .ok_or_else(|| {
                Diagnostic::syntax(
                    source.position,
                    "expected a source name ending in 's', such as 'scores'",
                )
            })?;
        let mut stages = Vec::new();
        self.skip_newlines()?;
        loop {
            stages.push(self.sentence_stage(&source.text, item_name, depth)?);
            self.skip_newlines()?;
            if self.at_word("Save") {
                break;
            }
        }
        self.take()?;
        self.require_word("as", "expected 'as' after 'Save'")?;
        let name = self.name()?;
        self.finish_sentence()?;
        self.finish_line("expected a newline after the sentence")?;
        self.skip_newlines()?;
        self.mark_here(LayoutRole::CloseBody);
        self.require_word("End", "expected 'End.' after 'Save as'")?;
        self.finish_sentence()?;

        let source_position = source.position;
        let source = Expression::new(ExpressionKind::Name(source), source_position)?;
        let value = Expression::new(
            ExpressionKind::Collection {
                item: Name {
                    text: SENTENCE_ITEM.into(),
                    position: opening,
                },
                source: Box::new(source),
                stages,
            },
            opening,
        )?;
        Ok(Statement::Declare {
            kind: BindingKind::Fixed,
            name,
            value,
        })
    }

    fn closes_block(
        &mut self,
        kind: BlockKind,
        opening: Position,
        style: BlockStyle,
    ) -> Result<bool, Diagnostic> {
        let (end_word, closing) = match style {
            BlockStyle::Compact => ("end", "end"),
            BlockStyle::Sentence => ("End", "End."),
        };
        self.skip_newlines()?;
        if self.at_end() {
            return Err(self.unclosed(kind, opening, closing));
        }
        let Some(word @ ("end" | "End")) = self.front_word() else {
            return Ok(false);
        };
        if word != end_word {
            return Err(Diagnostic::syntax(
                self.position(),
                format!("unexpected '{word}'; expected '{closing}' for this block"),
            ));
        }
        self.mark_here(LayoutRole::CloseBody);
        match style {
            BlockStyle::Compact => self.close(kind, opening)?,
            BlockStyle::Sentence => {
                self.take()?;
                self.finish_sentence()?;
            }
        }
        Ok(true)
    }

    fn block(
        &mut self,
        kind: BlockKind,
        opening: Position,
        depth: usize,
        part: BlockPart,
        style: BlockStyle,
    ) -> Result<(Vec<Statement>, BlockEnd), Diagnostic> {
        require_block_depth(depth, opening)?;
        let mut statements = Vec::new();
        loop {
            if let Some(ending) = self.block_end(kind, opening, part, style)? {
                return Ok((statements, ending));
            }
            statements.push(self.statement(depth)?);
            self.finish_line("expected a newline after the statement")?;
        }
    }

    #[inline(never)]
    fn block_end(
        &mut self,
        kind: BlockKind,
        opening: Position,
        part: BlockPart,
        style: BlockStyle,
    ) -> Result<Option<BlockEnd>, Diagnostic> {
        self.skip_newlines()?;
        let position = self.position();
        if self.closes_block(kind, opening, style)? {
            return match part {
                BlockPart::Last | BlockPart::BeforeElse => Ok(Some(BlockEnd::End)),
                BlockPart::BeforeOtherwise => Err(missing_otherwise(style, position)),
            };
        }
        match part {
            BlockPart::Last => Ok(None),
            BlockPart::BeforeElse => self.else_end(style),
            BlockPart::BeforeOtherwise => self.otherwise_end(style),
        }
    }

    fn otherwise_end(&mut self, style: BlockStyle) -> Result<Option<BlockEnd>, Diagnostic> {
        let word = match style {
            BlockStyle::Compact => "otherwise",
            BlockStyle::Sentence => "Otherwise",
        };
        if !self.at_word(word) {
            return Ok(None);
        }
        self.mark_here(LayoutRole::CloseBody);
        self.take()?;
        Ok(Some(BlockEnd::Otherwise))
    }

    fn else_end(&mut self, style: BlockStyle) -> Result<Option<BlockEnd>, Diagnostic> {
        let else_word = match style {
            BlockStyle::Compact => "else",
            BlockStyle::Sentence => "Else",
        };
        if !self.at_word(else_word) {
            return Ok(None);
        }
        self.mark_here(LayoutRole::CloseBody);
        self.take()?;
        if self.at_word("if") {
            self.take()?;
            return Ok(Some(BlockEnd::ElseIf));
        }
        self.finish_header(style, "expected a newline after 'else'")?;
        Ok(Some(BlockEnd::Else))
    }

    #[inline(never)]
    fn function(
        &mut self,
        opening: Position,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Statement, Diagnostic> {
        if depth > 0 {
            return Err(Diagnostic::syntax(
                opening,
                "functions can only be declared at top level",
            ));
        }
        let name = self.name()?;
        self.mark_here(LayoutRole::CallOpening);
        self.require_symbol(Symbol::OpenParen, "expected '(' after the function name")?;
        let mut parameters = Vec::new();
        if !self.at_symbol(Symbol::CloseParen) {
            loop {
                parameters.push(self.parameter()?);
                if !self.at_symbol(Symbol::Comma) {
                    break;
                }
                self.take()?;
            }
        }
        self.require_symbol(Symbol::CloseParen, "expected ',' or ')' after parameter")?;
        self.require_word(
            "returns",
            "expected 'returns' and a result type after the parameters",
        )?;
        let result = self.type_name()?;
        let failure = self.failure_clause()?;
        self.finish_header(style, "expected a newline after the function result type")?;
        self.in_function = true;
        let body = self.block(
            BlockKind::Function,
            opening,
            depth + 1,
            BlockPart::Last,
            style,
        );
        self.in_function = false;
        let (body, _) = body?;
        Ok(Statement::Function(Function {
            name,
            parameters,
            result,
            failure,
            body,
        }))
    }

    fn parameter(&mut self) -> Result<Parameter, Diagnostic> {
        let marked = matches!(
            self.tokens.get(1).map(|token| &token.kind),
            Some(TokenKind::Word(_))
        ) && matches!(
            self.tokens.get(2).map(|token| &token.kind),
            Some(TokenKind::Symbol(Symbol::Colon))
        );
        let mark = match self.front_word().and_then(mark_word).filter(|_| marked) {
            Some(mark) => Some((mark, self.take()?.position)),
            None => None,
        };
        let name = self.name()?;
        self.require_symbol(
            Symbol::Colon,
            "expected ':' and a type after parameter name",
        )?;
        Ok(Parameter {
            mark,
            name,
            kind: self.type_name()?,
        })
    }

    fn failure_clause(&mut self) -> Result<Option<RecordId>, Diagnostic> {
        if !self.at_word("or") {
            return Ok(None);
        }
        self.take()?;
        let message = "expected 'fails with' and a record name after 'or'";
        self.require_word("fails", message)?;
        self.require_word("with", message)?;
        if !self.front_word().is_some_and(is_record_name) {
            return Err(Diagnostic::syntax(
                self.position(),
                "expected a record name after 'fails with'",
            ));
        }
        let position = self.position();
        let record = self.record_reference()?;
        self.note_record(record, Place::Failure, position);
        Ok(Some(record))
    }

    #[inline(never)]
    fn record(
        &mut self,
        opening: Position,
        depth: usize,
        style: BlockStyle,
        resource: bool,
    ) -> Result<Statement, Diagnostic> {
        if depth > 0 {
            return Err(Diagnostic::syntax(
                opening,
                "records can only be declared at top level",
            ));
        }
        let name = self.record_name()?;
        self.finish_header(style, "expected a newline after the record name")?;
        let mut fields = Vec::new();
        loop {
            self.skip_newlines()?;
            if !self.next_symbol(Symbol::Colon)
                && self.closes_block(BlockKind::Record, opening, style)?
            {
                break;
            }
            let name = self.name()?;
            self.require_symbol(Symbol::Colon, "expected ':' and a type after field name")?;
            let kind = self.field_type()?;
            fields.push(Field { name, kind });
            self.finish_line("expected a newline after the field type")?;
        }
        if fields.is_empty() {
            return Err(Diagnostic::syntax(
                name.position,
                format!("record '{}' needs at least one field", name.text),
            ));
        }
        let id = self.record_id(Name {
            text: name.text.clone(),
            position: name.position,
        });
        Ok(Statement::Record(Record {
            id,
            name,
            fields,
            resource,
        }))
    }

    fn record_name(&mut self) -> Result<Name, Diagnostic> {
        let token = self.take()?;
        let TokenKind::Word(text) = token.kind else {
            return Err(Diagnostic::syntax(
                token.position,
                "expected a record name after 'record'",
            ));
        };
        if is_type_word(&text) {
            return Err(Diagnostic::syntax(
                token.position,
                format!("'{text}' is a built-in type and cannot name a record"),
            ));
        }
        if !is_record_name(&text) {
            return Err(Diagnostic::syntax(
                token.position,
                "record names start with a capital letter, such as 'Student'",
            ));
        }
        Ok(Name {
            text,
            position: token.position,
        })
    }

    fn field_type(&mut self) -> Result<Type, Diagnostic> {
        let kind = match self.front_word() {
            Some("Integer") => Type::Integer,
            Some("Text") => Type::Text,
            Some("Boolean") => Type::Boolean,
            Some("List")
                if self.words_at(1, &["of", "Integer"]) || self.words_at(1, &["of", "Text"]) =>
            {
                return Ok(Type::List(self.list_type()?));
            }
            _ => {
                return Err(Diagnostic::syntax(
                    self.position(),
                    "a field holds Integer, Text, Boolean, List of Integer, or List of Text",
                ));
            }
        };
        self.take()?;
        Ok(kind)
    }

    #[inline(never)]
    fn update_statement(
        &mut self,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Statement, Diagnostic> {
        let name = self.name()?;
        if !self.at_word("of") {
            self.require_word("to", "expected 'to' after update target")?;
            let value = self.handed_value(depth, style)?;
            return Ok(Statement::Set { name, value });
        }
        self.take()?;
        let target = self.name()?;
        self.require_word("to", "expected 'to' after update target")?;
        Ok(Statement::SetField(Box::new(FieldUpdate {
            field: name,
            target,
            value: self.handed_value(depth, style)?,
        })))
    }

    #[inline(never)]
    fn if_statement(
        &mut self,
        opening: Position,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Statement, Diagnostic> {
        let mut branches = Vec::new();
        let mut header = "expected a newline after the 'if' condition";
        loop {
            let condition = self.condition(depth, style, header)?;
            let (body, ending) = self.block(
                BlockKind::If,
                opening,
                depth + 1,
                BlockPart::BeforeElse,
                style,
            )?;
            branches.push(Branch { condition, body });
            let else_body = match ending {
                BlockEnd::End | BlockEnd::Otherwise => None,
                BlockEnd::Else => {
                    Some(self.body(BlockKind::If, opening, depth, BlockPart::Last, style)?)
                }
                BlockEnd::ElseIf => {
                    header = "expected a newline after the 'else if' condition";
                    continue;
                }
            };
            return Ok(Statement::If {
                branches,
                else_body,
            });
        }
    }

    #[inline(never)]
    fn condition(
        &mut self,
        depth: usize,
        style: BlockStyle,
        message: &str,
    ) -> Result<Expression, Diagnostic> {
        let condition = self.expression(0, depth)?;
        self.finish_header(style, message)?;
        Ok(condition)
    }

    fn body(
        &mut self,
        kind: BlockKind,
        opening: Position,
        depth: usize,
        part: BlockPart,
        style: BlockStyle,
    ) -> Result<Vec<Statement>, Diagnostic> {
        self.block(kind, opening, depth + 1, part, style)
            .map(|(body, _)| body)
    }

    #[inline(never)]
    fn try_statement(
        &mut self,
        opening: Position,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Statement, Diagnostic> {
        let mut block = self.try_header(opening, depth, style)?;
        let part = BlockPart::BeforeOtherwise;
        block.success = self.body(BlockKind::Try, opening, depth, part, style)?;
        block.problem = self.problem_name(style)?;
        block.failure = self.body(BlockKind::Try, opening, depth, BlockPart::Last, style)?;
        Ok(Statement::Try(block))
    }

    #[inline(never)]
    fn try_header(
        &mut self,
        position: Position,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Box<TryBlock>, Diagnostic> {
        let header = TryHeader {
            position,
            function: self.open_attempt()?,
            arguments: self.arguments(depth)?,
            value: self.success_name(style)?,
        };
        Ok(Box::new(TryBlock {
            header,
            success: Vec::new(),
            problem: None,
            failure: Vec::new(),
        }))
    }

    #[inline(never)]
    fn success_name(&mut self, style: BlockStyle) -> Result<Name, Diagnostic> {
        self.require_word("as", "expected 'as' and a name after the 'try' call")?;
        let name = self.name()?;
        self.finish_header(style, "expected a newline after the result name")?;
        Ok(name)
    }

    #[inline(never)]
    fn problem_name(&mut self, style: BlockStyle) -> Result<Option<Name>, Diagnostic> {
        let (name, message) = if self.at_word("as") {
            self.take()?;
            let message = "expected a newline after the failure name";
            (Some(self.name()?), message)
        } else {
            let message = "expected 'as' and a name, or a newline, after 'otherwise'";
            (None, message)
        };
        self.finish_header(style, message)?;
        Ok(name)
    }

    #[inline(never)]
    fn while_statement(
        &mut self,
        opening: Position,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Statement, Diagnostic> {
        let header = "expected a newline after the 'while' condition";
        let condition = self.condition(depth, style, header)?;
        let body = self.body(BlockKind::While, opening, depth, BlockPart::Last, style)?;
        Ok(Statement::While { condition, body })
    }

    #[inline(never)]
    fn repeat_statement(
        &mut self,
        opening: Position,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Statement, Diagnostic> {
        let count = self.repeat_count(depth, style)?;
        let body = self.body(BlockKind::Repeat, opening, depth, BlockPart::Last, style)?;
        Ok(Statement::Repeat { count, body })
    }

    #[inline(never)]
    fn repeat_count(&mut self, depth: usize, style: BlockStyle) -> Result<Expression, Diagnostic> {
        let count = self.expression(0, depth)?;
        self.require_word("times", "expected 'times' after the repeat count")?;
        self.finish_header(style, "expected a newline after 'times'")?;
        Ok(count)
    }

    #[inline(never)]
    fn for_statement(&mut self, opening: Position, depth: usize) -> Result<Statement, Diagnostic> {
        let (item, value) = self.loop_names()?;
        let source = self.loop_source(depth)?;
        let body = self.body(
            BlockKind::For,
            opening,
            depth,
            BlockPart::Last,
            BlockStyle::Compact,
        )?;
        Ok(Statement::ForEach(Box::new(ForEach {
            item,
            value,
            source,
            body,
        })))
    }

    #[inline(never)]
    fn loop_names(&mut self) -> Result<(Name, Option<Name>), Diagnostic> {
        self.require_word("each", "expected 'each' after 'for'")?;
        let item = self.name()?;
        let value = if self.at_symbol(Symbol::Comma) {
            self.take()?;
            Some(self.name()?)
        } else {
            None
        };
        self.require_word("in", "expected 'in' after the loop item name")?;
        Ok((item, value))
    }

    #[inline(never)]
    fn loop_source(&mut self, depth: usize) -> Result<Expression, Diagnostic> {
        let source = self.expression(0, depth)?;
        self.open_body("expected a newline after the loop source")?;
        Ok(source)
    }

    fn argument_position(&mut self) -> Result<i64, Diagnostic> {
        let token = self.take()?;
        let TokenKind::Integer(digits) = token.kind else {
            return Err(Diagnostic::syntax(
                token.position,
                "expected a position such as 1 after 'argument'",
            ));
        };
        let number = digits.parse::<i64>().map_err(|_| {
            Diagnostic::syntax(
                token.position,
                "integer literal is outside the signed 64-bit range",
            )
        })?;
        if number == 0 {
            return Err(Diagnostic::syntax(
                token.position,
                "argument positions start at 1",
            ));
        }
        Ok(number)
    }

    #[inline(never)]
    fn read_statement(
        &mut self,
        position: Position,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Statement, Diagnostic> {
        if depth != 0 {
            return Err(Diagnostic::syntax(
                position,
                "read is only allowed at top level, outside blocks and functions",
            ));
        }
        let name = self.name()?;
        self.require_word("from", "expected 'from' after the binding name")?;
        let input = match self.front_word() {
            Some("argument") => {
                self.take()?;
                Input::Argument(self.argument_position()?)
            }
            Some("file") => {
                self.take()?;
                Input::File(Box::new(self.expression(0, depth)?))
            }
            _ => {
                return Err(Diagnostic::syntax(
                    self.position(),
                    "expected 'argument' or 'file' after 'from'",
                ));
            }
        };
        self.require_word("as", "expected 'as' and a type after the input")?;
        let type_position = self.position();
        let kind = self.type_name()?;
        if style == BlockStyle::Sentence {
            self.finish_sentence()?;
        }
        Ok(Statement::Read(Box::new(Read {
            position,
            name,
            input,
            kind,
            type_position,
        })))
    }

    fn statement(&mut self, depth: usize) -> Result<Statement, Diagnostic> {
        let (word, position) = self.statement_word()?;
        let style = if starts_with_capital(&word) {
            BlockStyle::Sentence
        } else {
            BlockStyle::Compact
        };
        match word.as_str() {
            "read" | "Read" => self.read_statement(position, depth, style),
            "let" | "Let" => self.declaration(BindingKind::Fixed, depth, style),
            "var" => self.declaration(BindingKind::Variable, depth, style),
            "set" | "Set" => self.update_statement(depth, style),
            "show" | "Show" => self.show_statement(position, depth, style),
            "From" => self.sentence_pipeline(position, depth),
            "return" | "Return" => self.return_statement(position, depth, style),
            "fail" | "Fail" => self.fail_statement(position, depth, style),
            "try" | "Try" => self.try_statement(position, depth, style),
            "if" | "If" => self.if_statement(position, depth, style),
            "while" | "While" => self.while_statement(position, depth, style),
            "repeat" | "Repeat" => self.repeat_statement(position, depth, style),
            "for" => self.for_statement(position, depth),
            "function" | "Function" => self.function(position, depth, style),
            "record" | "Record" => self.record(position, depth, style, false),
            "resource" | "Resource" if self.at_word("record") => {
                self.resource_record(position, depth, style)
            }
            "release" | "Release" if self.front_word().is_some() => self.release_statement(style),
            _ => Err(unexpected_word(&word, position)),
        }
    }

    #[inline(never)]
    fn statement_word(&mut self) -> Result<(String, Position), Diagnostic> {
        let Token { kind, position } = self.take()?;
        match kind {
            TokenKind::Word(word) => Ok((word, position)),
            TokenKind::Text(_)
            | TokenKind::Integer(_)
            | TokenKind::Symbol(_)
            | TokenKind::Newline
            | TokenKind::EndOfFile => Err(Diagnostic::syntax(
                position,
                "expected a declaration, update, 'show', or block statement",
            )),
        }
    }

    #[inline(never)]
    fn declaration(
        &mut self,
        kind: BindingKind,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Statement, Diagnostic> {
        let name = self.name()?;
        let kind = match style {
            BlockStyle::Compact => {
                self.require_symbol(Symbol::Equals, "expected '=' after binding name")?;
                kind
            }
            BlockStyle::Sentence => self.sentence_binding_kind()?,
        };
        let value = self.handed_value(depth, style)?;
        Ok(Statement::Declare { kind, name, value })
    }

    #[inline(never)]
    fn sentence_binding_kind(&mut self) -> Result<BindingKind, Diagnostic> {
        if self.at_word("start") {
            self.take()?;
            self.require_word("at", "expected 'at' after 'start'")?;
            return Ok(BindingKind::Variable);
        }
        self.require_word("be", "expected 'be' or 'start at' after the binding name")?;
        Ok(BindingKind::Fixed)
    }

    #[inline(never)]
    fn show_statement(
        &mut self,
        position: Position,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Statement, Diagnostic> {
        if self.in_function {
            return Err(Diagnostic::syntax(
                position,
                "show is not allowed inside a function; return the value and show it at top level",
            ));
        }
        self.statement_value(depth, style).map(Statement::Show)
    }

    #[inline(never)]
    fn return_statement(
        &mut self,
        position: Position,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Statement, Diagnostic> {
        if !self.in_function {
            return Err(Diagnostic::syntax(
                position,
                "return is only allowed inside a function",
            ));
        }
        self.statement_value(depth, style).map(Statement::Return)
    }

    #[inline(never)]
    fn resource_record(
        &mut self,
        opening: Position,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Statement, Diagnostic> {
        self.take()?;
        self.record(opening, depth, style, true)
    }

    #[inline(never)]
    fn release_statement(&mut self, style: BlockStyle) -> Result<Statement, Diagnostic> {
        let name = self.name()?;
        if style == BlockStyle::Sentence {
            self.finish_sentence()?;
        }
        Ok(Statement::Release(name))
    }

    #[inline(never)]
    fn fail_statement(
        &mut self,
        position: Position,
        depth: usize,
        style: BlockStyle,
    ) -> Result<Statement, Diagnostic> {
        self.require_word("with", "expected 'with' and a record after 'fail'")?;
        let value = self.statement_value(depth, style)?;
        Ok(Statement::Fail(Box::new(Fail { value, position })))
    }
}

impl<'a> Parser<'a> {
    pub(crate) fn new(tokens: Vec<Token>, layout: Option<&'a mut Vec<LayoutMark>>) -> Self {
        Self {
            tokens: tokens.into(),
            last_position: Position { line: 1, column: 1 },
            in_function: false,
            uses: Vec::new(),
            listed_records: HashMap::new(),
            first_record: 0,
            record_names: Vec::new(),
            record_uses: Vec::new(),
            layout,
        }
    }

    pub(crate) fn uses(&self) -> &[Use] {
        &self.uses
    }

    pub(crate) fn set_records(&mut self, listed: HashMap<String, RecordId>, first: usize) {
        self.listed_records = listed;
        self.first_record = first;
    }

    pub(crate) fn next_use(&mut self) -> Result<Option<Name>, Diagnostic> {
        self.skip_newlines()?;
        let style = match self.front_word() {
            Some("use") => BlockStyle::Compact,
            Some("Use") => BlockStyle::Sentence,
            _ => return Ok(None),
        };
        self.take()?;
        let names = self.used_names()?;
        let path = self.used_path()?;
        if style == BlockStyle::Sentence {
            self.finish_sentence()?;
        }
        self.finish_line("expected a newline after the statement")?;
        self.uses.push(Use {
            names,
            path: path.clone(),
        });
        Ok(Some(path))
    }

    fn used_names(&mut self) -> Result<Vec<Name>, Diagnostic> {
        let mut names = Vec::new();
        loop {
            let names_missing = match self.front_word() {
                Some("from") => !self.next_symbol(Symbol::Comma) && !self.next_word("from"),
                Some(_) => false,
                None => true,
            };
            if names_missing {
                return Err(Diagnostic::syntax(
                    self.position(),
                    "expected the names to use before 'from'",
                ));
            }
            names.push(self.name()?);
            if !self.at_symbol(Symbol::Comma) {
                self.require_word("from", "expected ',' or 'from' after a name to use")?;
                return Ok(names);
            }
            self.take()?;
        }
    }

    fn used_path(&mut self) -> Result<Name, Diagnostic> {
        let Token { kind, position } = self.take()?;
        let TokenKind::Text(text) = kind else {
            return Err(Diagnostic::syntax(
                position,
                "expected a file name in quotes after 'from'",
            ));
        };
        require_relative_path(&text).map_err(|message| Diagnostic::syntax(position, message))?;
        Ok(Name { text, position })
    }

    pub(crate) fn program(mut self) -> Result<Program, Diagnostic> {
        let mut statements = Vec::new();
        while self.starts_statement()? {
            statements.push(self.top_level_statement()?);
        }
        Ok(self.into_program(statements))
    }

    pub(crate) fn declarations(mut self) -> Result<Program, Diagnostic> {
        let mut statements = Vec::new();
        while self.starts_statement()? {
            let position = self.position();
            let statement = self.top_level_statement()?;
            if !matches!(statement, Statement::Function(_) | Statement::Record(_)) {
                return Err(Diagnostic::syntax(
                    position,
                    "a file that another file uses can only contain 'use', records, and functions",
                ));
            }
            statements.push(statement);
        }
        Ok(self.into_program(statements))
    }

    fn starts_statement(&mut self) -> Result<bool, Diagnostic> {
        self.skip_newlines()?;
        Ok(!self.at_end())
    }

    fn top_level_statement(&mut self) -> Result<Statement, Diagnostic> {
        let statement = self.statement(0)?;
        self.finish_line("expected a newline after the statement")?;
        Ok(statement)
    }

    fn into_program(self, statements: Vec<Statement>) -> Program {
        Program {
            uses: self.uses,
            statements,
            record_names: self.record_names,
            first_record: self.first_record,
            record_uses: self.record_uses,
        }
    }
}

fn require_relative_path(path: &str) -> Result<(), &'static str> {
    if path.contains(['\\', '\n', '\r', '\t']) {
        return Err("separate folders with '/' in the path to a used file");
    }
    let names_drive =
        |part: &str| matches!(part.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic());
    if path.starts_with('/') || path.split('/').any(names_drive) {
        return Err(
            "write the path to a used file from this file's folder, not from the top of the disk",
        );
    }
    let file = path.rsplit_once('/').map_or(path, |(_, file)| file);
    if file.strip_suffix(".ngbl").is_none_or(str::is_empty) {
        return Err("a used file must have the .ngbl extension");
    }
    Ok(())
}

#[inline(never)]
fn unexpected_word(word: &str, position: Position) -> Diagnostic {
    match word {
        "end" | "End" => {
            Diagnostic::syntax(position, format!("unexpected '{word}'; no block is open"))
        }
        "use" | "Use" => Diagnostic::syntax(
            position,
            "'use' lines must come before every other statement",
        ),
        "else" => Diagnostic::syntax(
            position,
            "unexpected 'else'; it must follow an 'if' block that has no 'else' yet",
        ),
        "Else" => Diagnostic::syntax(
            position,
            "unexpected 'Else'; it must follow an 'If' block that has no 'Else' yet",
        ),
        "otherwise" => Diagnostic::syntax(
            position,
            "unexpected 'otherwise'; it must follow the first part of a 'try' block",
        ),
        "Otherwise" => Diagnostic::syntax(
            position,
            "unexpected 'Otherwise'; it must follow the first part of a 'Try' block",
        ),
        _ => Diagnostic::syntax(
            position,
            "expected 'let', 'var', 'read', 'set', 'show', 'if', 'while', 'repeat', 'for each', 'try', 'return', 'fail', 'release', 'function', 'record', or 'resource record'; use 'set' to update an existing binding",
        ),
    }
}

#[inline(never)]
fn missing_otherwise(style: BlockStyle, position: Position) -> Diagnostic {
    let message = match style {
        BlockStyle::Compact => {
            "expected 'otherwise' before 'end'; a 'try' block must say what happens on failure"
        }
        BlockStyle::Sentence => {
            "expected 'Otherwise' before 'End'; a 'Try' block must say what happens on failure"
        }
    };
    Diagnostic::syntax(position, message)
}

#[inline(never)]
fn expected_expression(position: Position) -> Diagnostic {
    Diagnostic::syntax(
        position,
        "expected a text literal or name, or a numeric/list expression",
    )
}

#[inline(never)]
fn integer_literal(digits: &str, position: Position) -> Result<Expression, Diagnostic> {
    let value = digits.parse::<i64>().map_err(|_| {
        Diagnostic::syntax(
            position,
            "integer literal is outside the signed 64-bit range",
        )
    })?;
    Expression::new(ExpressionKind::Integer(value), position)
}

#[inline(never)]
fn division(
    name: String,
    arguments: Vec<Expression>,
    position: Position,
) -> Result<ExpressionKind, Diagnostic> {
    let operator = if name == "quotient" {
        BinaryOperator::Divide
    } else {
        BinaryOperator::Remainder
    };
    let found = arguments.len();
    let [left, right] =
        <[Expression; 2]>::try_from(arguments).map_err(|_| Diagnostic::ArgumentCount {
            position,
            name,
            expected: 2,
            found,
        })?;
    Ok(ExpressionKind::Binary {
        left: Box::new(left),
        operator,
        right: Box::new(right),
    })
}

#[inline(never)]
fn require_block_depth(depth: usize, opening: Position) -> Result<(), Diagnostic> {
    if depth > MAX_NESTING_DEPTH {
        return Err(Diagnostic::syntax(
            opening,
            "block nesting exceeds 128 levels",
        ));
    }
    Ok(())
}

#[inline(never)]
fn list_append(
    source: Expression,
    value: Box<Expression>,
    position: Position,
) -> Result<Expression, Diagnostic> {
    Expression::new(
        ExpressionKind::Append {
            source: Box::new(source),
            value,
        },
        position,
    )
}

fn mark_word(word: &str) -> Option<Mark> {
    match word {
        "change" => Some(Mark::Change),
        "give" => Some(Mark::Give),
        _ => None,
    }
}

#[inline(never)]
fn reject_marks(function: &str, arguments: &[Expression]) -> Result<(), Diagnostic> {
    for argument in arguments {
        if let ExpressionKind::Marked(mark, _) = argument.kind {
            return Err(mark.unwanted_by(function, argument.position));
        }
    }
    Ok(())
}

fn is_reserved(word: &str) -> bool {
    matches!(
        word,
        "let"
            | "var"
            | "set"
            | "to"
            | "show"
            | "end"
            | "true"
            | "false"
            | "not"
            | "and"
            | "or"
            | "quotient"
            | "remainder"
    )
}

fn is_division(word: &str) -> bool {
    matches!(word, "quotient" | "remainder")
}

fn continues_after_name(word: &str) -> bool {
    matches!(
        word,
        "is" | "in" | "as" | "of" | "adding" | "changing" | "removing" | "otherwise"
    ) || (is_reserved(word) && !is_division(word))
}

fn begins_value(word: &str) -> bool {
    matches!(word, "true" | "false" | "not") || (word != "has" && !continues_after_name(word))
}

fn starts_with_capital(word: &str) -> bool {
    word.starts_with(|first: char| first.is_ascii_uppercase())
}

fn is_type_word(word: &str) -> bool {
    matches!(word, "Text" | "Integer" | "Boolean" | "List" | "Dictionary")
}

fn is_record_name(word: &str) -> bool {
    starts_with_capital(word) && !is_type_word(word)
}

fn is_comparison(operator: BinaryOperator) -> bool {
    matches!(
        operator,
        BinaryOperator::Equal
            | BinaryOperator::NotEqual
            | BinaryOperator::Less
            | BinaryOperator::LessEqual
            | BinaryOperator::Greater
            | BinaryOperator::GreaterEqual
    )
}

fn require_unchained(
    left: &Expression,
    operator: BinaryOperator,
    position: Position,
) -> Result<(), Diagnostic> {
    if is_comparison(operator) && left.is_ungrouped_comparison() {
        return Err(Diagnostic::syntax(
            position,
            "comparisons cannot be chained; put parentheses around the first comparison",
        ));
    }
    Ok(())
}

fn require_and_grouping(
    left: &Expression,
    right: &Expression,
    position: Position,
) -> Result<(), Diagnostic> {
    let reading = if left.is_ungrouped_and() {
        "(... and ...) or ..."
    } else if right.is_ungrouped_and() {
        "... or (... and ...)"
    } else {
        return Ok(());
    };
    Err(Diagnostic::syntax(
        position,
        format!("mixing 'and' and 'or' needs parentheses; this reads as '{reading}'"),
    ))
}

fn symbol_operator(symbol: Symbol) -> Option<(BinaryOperator, u8)> {
    match symbol {
        Symbol::Less => Some((BinaryOperator::Less, COMPARISON_PRECEDENCE)),
        Symbol::LessEqual => Some((BinaryOperator::LessEqual, COMPARISON_PRECEDENCE)),
        Symbol::Greater => Some((BinaryOperator::Greater, COMPARISON_PRECEDENCE)),
        Symbol::GreaterEqual => Some((BinaryOperator::GreaterEqual, COMPARISON_PRECEDENCE)),
        Symbol::Plus => Some((BinaryOperator::Add, 5)),
        Symbol::Minus => Some((BinaryOperator::Subtract, 5)),
        Symbol::Star => Some((BinaryOperator::Multiply, 6)),
        Symbol::EqualEqual
        | Symbol::NotEqual
        | Symbol::Slash
        | Symbol::Percent
        | Symbol::Equals
        | Symbol::OpenParen
        | Symbol::CloseParen
        | Symbol::OpenBracket
        | Symbol::CloseBracket
        | Symbol::Comma
        | Symbol::Colon
        | Symbol::Period => None,
    }
}

pub(crate) fn parse(tokens: Vec<Token>) -> Result<Program, Diagnostic> {
    parse_tokens(tokens, None)
}

pub(crate) fn parse_with_layout(tokens: Vec<Token>) -> Result<Vec<LayoutMark>, Diagnostic> {
    let mut layout = Vec::new();
    parse_tokens(tokens, Some(&mut layout))?;
    Ok(layout)
}

fn parse_tokens(
    tokens: Vec<Token>,
    layout: Option<&mut Vec<LayoutMark>>,
) -> Result<Program, Diagnostic> {
    let mut parser = Parser::new(tokens, layout);
    while parser.next_use()?.is_some() {}
    parser.program()
}
