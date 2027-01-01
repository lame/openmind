//! Finds the SQL in Rust source whose macros are written out, so that a text made with `concat!` is
//! one text. Source as a person writes it would show only the pieces.

use serde::Serialize;
use syn::visit::{self, Visit};
use syn::{Block, Expr, ExprLit, ExprStruct, Ident, Item, Lit, Stmt};

/// One text in the code that is SQL.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Statement {
    /// The modules and the function or constant around it, such as `repos::pay::owed`.
    pub place: String,
    pub sqlite: String,
    /// The second text, where `two_texts!` names one.
    pub postgres: Option<String>,
    /// Whether it is the text of a `Migration`, which has to be a file.
    pub is_step: bool,
}

const FIRST_WORDS: [&str; 13] = [
    "SELECT",
    "INSERT",
    "UPDATE",
    "DELETE",
    "REPLACE",
    "WITH",
    "VALUES",
    "CREATE",
    "ALTER",
    "DROP",
    "PRAGMA",
    "SAVEPOINT",
    "ANALYZE",
];

/// Every statement in `source`, in the order of the code.
pub fn find(source: &str) -> syn::Result<Vec<Statement>> {
    let mut finder = Finder::default();
    finder.visit_file(&syn::parse_file(source)?);
    Ok(finder.found)
}

/// Without the spaces, comments and brackets before the first word.
fn from_first_word(text: &str) -> &str {
    let text = text.trim_start_matches(|letter: char| letter.is_whitespace() || letter == '(');
    let after = match (text.strip_prefix("--"), text.strip_prefix("/*")) {
        (Some(comment), _) => comment.split_once('\n'),
        (None, Some(comment)) => comment.split_once("*/"),
        (None, None) => return text,
    };
    after.map_or("", |(_, rest)| from_first_word(rest))
}

/// In capitals or not. A sentence that begins with such a word is taken for SQL too, and is then
/// refused where anyone sees it.
fn is_sql(text: &str) -> bool {
    let text = from_first_word(text).trim_end();
    let first = text
        .split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_')
        .next()
        .unwrap_or_default();
    let is_known = FIRST_WORDS
        .iter()
        .any(|word| word.eq_ignore_ascii_case(first));
    is_known && text.len() > first.len()
}

fn text_of(expression: &Expr) -> Option<String> {
    let Expr::Lit(ExprLit {
        lit: Lit::Str(text),
        ..
    }) = expression
    else {
        return None;
    };
    Some(text.value())
}

/// The two texts of `two_texts!`: a constant without a name, and the text for `SQLite` after it.
fn pair(block: &Block) -> Option<(String, String)> {
    let [Stmt::Item(Item::Const(postgres)), Stmt::Expr(sqlite, None)] = block.stmts.as_slice()
    else {
        return None;
    };
    if postgres.ident != "_" {
        return None;
    }
    text_of(sqlite).zip(text_of(&postgres.expr))
}

#[derive(Default)]
struct Finder {
    place: Vec<String>,
    found: Vec<Statement>,
}

impl Finder {
    fn add(&mut self, sqlite: String, postgres: Option<String>) {
        self.found.push(Statement {
            place: self.place.join("::"),
            sqlite,
            postgres,
            is_step: false,
        });
    }

    fn inside(&mut self, name: &Ident, go: impl FnOnce(&mut Self)) {
        self.place.push(name.to_string());
        go(self);
        self.place.pop();
    }
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        self.inside(&item.ident, |finder| visit::visit_item_mod(finder, item));
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.inside(&item.sig.ident, |finder| visit::visit_item_fn(finder, item));
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.inside(&item.sig.ident, |finder| {
            visit::visit_impl_item_fn(finder, item);
        });
    }

    fn visit_item_const(&mut self, item: &'ast syn::ItemConst) {
        self.inside(&item.ident, |finder| visit::visit_item_const(finder, item));
    }

    fn visit_item_static(&mut self, item: &'ast syn::ItemStatic) {
        self.inside(&item.ident, |finder| visit::visit_item_static(finder, item));
    }

    fn visit_block(&mut self, block: &'ast Block) {
        match pair(block) {
            Some((sqlite, postgres)) => self.add(sqlite, Some(postgres)),
            None => visit::visit_block(self, block),
        }
    }

    fn visit_expr_struct(&mut self, made: &'ast ExprStruct) {
        let is_step = made
            .path
            .segments
            .last()
            .is_some_and(|name| name.ident == "Migration");
        if !is_step {
            return visit::visit_expr_struct(self, made);
        }
        let sql = made
            .fields
            .iter()
            .filter(|field| matches!(&field.member, syn::Member::Named(name) if name == "sql"));
        for text in sql.filter_map(|field| text_of(&field.expr)) {
            self.found.push(Statement {
                place: self.place.join("::"),
                sqlite: text,
                postgres: None,
                is_step: true,
            });
        }
    }

    fn visit_attribute(&mut self, _: &'ast syn::Attribute) {}

    fn visit_lit_str(&mut self, text: &'ast syn::LitStr) {
        let text = text.value();
        if is_sql(&text) {
            self.add(text, None);
        }
    }
}

#[cfg(test)]
mod tests;
