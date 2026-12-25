//! The complexity of a Rust function, counted the way `ESLint` counts it for TypeScript.
//!
//! A function starts at 1. Each `if`, `let ... else`, loop, `&&`, `||`, match guard, and match arm
//! with logic in it adds 1. An arm that is only a value or one call adds nothing, so a full state
//! table stays allowed. A closure counts towards the function it is written in; a function inside
//! a function counts on its own. The inside of a macro is not seen.

#[cfg(test)]
mod tests;

use syn::visit::{self, Visit};
use syn::{BinOp, Block, Expr, Stmt};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub line: usize,
    pub complexity: u32,
}

/// Every function in a source file, in the order written.
///
/// # Errors
/// When the text is not Rust.
pub fn measure(source: &str) -> syn::Result<Vec<Function>> {
    let mut functions = Functions(Vec::new());
    functions.visit_file(&syn::parse_file(source)?);
    Ok(functions.0)
}

struct Functions(Vec<Function>);

impl Functions {
    fn add(&mut self, signature: &syn::Signature, body: &Block) {
        let mut branches = Branches(1);
        branches.visit_block(body);
        self.0.push(Function {
            name: signature.ident.to_string(),
            line: signature.ident.span().start().line,
            complexity: branches.0,
        });
    }
}

impl<'ast> Visit<'ast> for Functions {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.add(&item.sig, &item.block);
        visit::visit_item_fn(self, item);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.add(&item.sig, &item.block);
        visit::visit_impl_item_fn(self, item);
    }

    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        if let Some(body) = &item.default {
            self.add(&item.sig, body);
        }
        visit::visit_trait_item_fn(self, item);
    }
}

struct Branches(u32);

impl Branches {
    fn add(&mut self) {
        self.0 = self.0.saturating_add(1);
    }
}

impl<'ast> Visit<'ast> for Branches {
    fn visit_expr_if(&mut self, expr: &'ast syn::ExprIf) {
        self.add();
        visit::visit_expr_if(self, expr);
    }

    fn visit_expr_while(&mut self, expr: &'ast syn::ExprWhile) {
        self.add();
        visit::visit_expr_while(self, expr);
    }

    fn visit_expr_for_loop(&mut self, expr: &'ast syn::ExprForLoop) {
        self.add();
        visit::visit_expr_for_loop(self, expr);
    }

    fn visit_expr_loop(&mut self, expr: &'ast syn::ExprLoop) {
        self.add();
        visit::visit_expr_loop(self, expr);
    }

    fn visit_expr_binary(&mut self, expr: &'ast syn::ExprBinary) {
        if matches!(expr.op, BinOp::And(_) | BinOp::Or(_)) {
            self.add();
        }
        visit::visit_expr_binary(self, expr);
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        if local
            .init
            .as_ref()
            .is_some_and(|init| init.diverge.is_some())
        {
            self.add();
        }
        visit::visit_local(self, local);
    }

    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        if has_logic(&arm.body) {
            self.add();
        }
        visit::visit_arm(self, arm);
    }

    fn visit_pat_guard(&mut self, guard: &'ast syn::PatGuard) {
        self.add();
        visit::visit_pat_guard(self, guard);
    }

    fn visit_item(&mut self, _: &'ast syn::Item) {
        // A function inside this one is measured on its own.
    }
}

/// Whether a match arm does more than give a value or make one call.
fn has_logic(body: &Expr) -> bool {
    let Expr::Block(block) = body else {
        return decides(body);
    };
    match block.block.stmts.as_slice() {
        [Stmt::Expr(only, _)] => decides(only),
        [] | [Stmt::Macro(_)] => false,
        _ => true,
    }
}

fn decides(expr: &Expr) -> bool {
    let mut branches = Branches(0);
    branches.visit_expr(expr);
    branches.0 > 0 || matches!(expr, Expr::Match(_))
}
