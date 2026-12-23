use syn::{
    Ident,
    visit::{self, Visit},
};

/// Finds the variables that an expression uses from the code around it.
///
/// Only the syntax is known here, so names are told apart by how they are
/// written. `Some` and other names in camel case are types or variants, and
/// the name in front of a call's arguments is a function. Names inside macro
/// calls are not found.
#[derive(Default)]
pub struct Captures {
    /// The names bound inside the expression that are visible at the current
    /// position.
    locals: Vec<Ident>,
    captures: Vec<Ident>,
}

impl Captures {
    /// Returns every captured variable once, in the order of first use.
    #[must_use]
    pub fn collect(expr: &syn::Expr) -> Vec<Ident> {
        let mut captures = Self::default();
        captures.visit_expr(expr);
        captures.captures
    }

    /// Runs `visit` and forgets the names it bound.
    fn scope(&mut self, visit: impl FnOnce(&mut Self)) {
        let outer = self.locals.len();
        visit(self);
        self.locals.truncate(outer);
    }
}

impl Visit<'_> for Captures {
    fn visit_expr_path(&mut self, path: &syn::ExprPath) {
        let Some(ident) = path.path.get_ident() else {
            return;
        };
        if !is_camel_case(ident) && !self.locals.contains(ident) && !self.captures.contains(ident) {
            self.captures.push(ident.clone());
        }
    }

    fn visit_expr_call(&mut self, call: &syn::ExprCall) {
        if !matches!(&*call.func, syn::Expr::Path(_)) {
            self.visit_expr(&call.func);
        }
        for arg in &call.args {
            self.visit_expr(arg);
        }
    }

    fn visit_pat_ident(&mut self, pat: &syn::PatIdent) {
        // An uppercase name in a pattern is a constant or a variant.
        if !starts_uppercase(&pat.ident) {
            self.locals.push(pat.ident.clone());
        }
        visit::visit_pat_ident(self, pat);
    }

    fn visit_expr_closure(&mut self, closure: &syn::ExprClosure) {
        self.scope(|this| visit::visit_expr_closure(this, closure));
    }

    fn visit_arm(&mut self, arm: &syn::Arm) {
        self.scope(|this| visit::visit_arm(this, arm));
    }

    fn visit_expr_if(&mut self, expr: &syn::ExprIf) {
        // The names of an `if let` are not visible in the `else` branch.
        self.scope(|this| {
            this.visit_expr(&expr.cond);
            this.visit_block(&expr.then_branch);
        });
        if let Some((_, otherwise)) = &expr.else_branch {
            self.visit_expr(otherwise);
        }
    }

    fn visit_expr_while(&mut self, expr: &syn::ExprWhile) {
        self.scope(|this| visit::visit_expr_while(this, expr));
    }

    fn visit_expr_let(&mut self, expr: &syn::ExprLet) {
        self.visit_expr(&expr.expr);
        self.visit_pat(&expr.pat);
    }

    fn visit_expr_for_loop(&mut self, expr: &syn::ExprForLoop) {
        self.visit_expr(&expr.expr);
        self.scope(|this| {
            this.visit_pat(&expr.pat);
            this.visit_block(&expr.body);
        });
    }

    fn visit_block(&mut self, block: &syn::Block) {
        self.scope(|this| {
            // Items are visible in the whole block, even before they are
            // declared.
            for stmt in &block.stmts {
                match stmt {
                    syn::Stmt::Item(syn::Item::Const(item)) => {
                        this.locals.push(item.ident.clone());
                    }
                    syn::Stmt::Item(syn::Item::Static(item)) => {
                        this.locals.push(item.ident.clone());
                    }
                    syn::Stmt::Item(syn::Item::Fn(item)) => {
                        this.locals.push(item.sig.ident.clone());
                    }
                    _ => {}
                }
            }
            visit::visit_block(this, block);
        });
    }

    fn visit_local(&mut self, local: &syn::Local) {
        // `let x = x + 1;` reads the outer `x`.
        if let Some(init) = &local.init {
            self.visit_expr(&init.expr);
            if let Some((_, diverge)) = &init.diverge {
                self.visit_expr(diverge);
            }
        }
        self.visit_pat(&local.pat);
    }

    // Items cannot use the variables around them, and types contain none.
    fn visit_item(&mut self, _item: &syn::Item) {}
    fn visit_type(&mut self, _ty: &syn::Type) {}
}

fn starts_uppercase(ident: &Ident) -> bool {
    ident.to_string().starts_with(char::is_uppercase)
}

/// Whether the name is written like `Some`, unlike `count` or `MAX`.
fn is_camel_case(ident: &Ident) -> bool {
    starts_uppercase(ident) && ident.to_string().contains(char::is_lowercase)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn captures(source: &str) -> Vec<String> {
        Captures::collect(&syn::parse_str(source).unwrap())
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn every_variable_is_found_once_in_order() {
        assert_eq!(captures("items.len() + step * items[0]"), ["items", "step"]);
        assert_eq!(captures("Point { x, y: top }"), ["x", "top"]);
        assert_eq!(captures("user.name"), ["user"]);
        assert_eq!(captures("count < MAX"), ["count", "MAX"]);
        assert!(captures("1 + 2").is_empty());
    }

    #[test]
    fn functions_types_and_variants_are_not_captured() {
        assert_eq!(captures("double(step)"), ["step"]);
        assert_eq!(captures("Some(value).or(None)"), ["value"]);
        assert_eq!(captures("math::PI * f64::from(radius)"), ["radius"]);
        assert_eq!(captures("(handlers.click)(event)"), ["handlers", "event"]);
    }

    #[test]
    fn closure_parameters_are_local() {
        assert_eq!(captures("|e| count.set(e.value())"), ["count"]);
        assert_eq!(captures("|(a, Point { x, .. })| a + x + b"), ["b"]);
        assert_eq!(captures("(|x| x)(1) + x"), ["x"]);
    }

    #[test]
    fn let_is_local_after_its_own_value() {
        assert_eq!(captures("{ let x = y; x }"), ["y"]);
        assert_eq!(captures("{ let x = x + 1; x }"), ["x"]);
        assert_eq!(captures("{ { let x = 1; } x }"), ["x"]);
        assert_eq!(
            captures("{ let Some(x) = y else { return z }; x }"),
            ["y", "z"]
        );
    }

    #[test]
    fn conditions_bind_names_only_for_their_own_branch() {
        assert_eq!(captures("if let Some(x) = y { x } else { z }"), ["y", "z"]);
        assert_eq!(captures("if let Some(x) = y { 0 } else { x }"), ["y", "x"]);
        assert_eq!(
            captures("if let Some(x) = y && x > min { x } else { 0 }"),
            ["y", "min"]
        );
        assert_eq!(
            captures("while let Some(x) = next.take() { f(x) }"),
            ["next"]
        );
    }

    #[test]
    fn match_arms_and_loops_bind_their_own_names() {
        assert_eq!(
            captures("match value { Some(x) if x > min => x, None => 0, other => x }"),
            ["value", "min", "x"],
        );
        assert_eq!(captures("for x in x { sum(x) }"), ["x"]);
    }

    #[test]
    fn items_in_a_block_are_local() {
        assert_eq!(
            captures("{ let y = MAX + x; const MAX: u32 = 3; fn f() { hidden } y }"),
            ["x"],
        );
    }
}
