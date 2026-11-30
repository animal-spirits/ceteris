//! The messages of a Fluent file and the variables each one takes, in order of first use. Shared
//! by `build.rs`, which generates the `Strings` global from them, and the strings tests.

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};

/// `(id, variables)` for every message, in file order. A message without a value, an attribute
/// or a term is refused: the strings model has no place for them yet.
pub fn messages(source: &str) -> Result<Vec<(String, Vec<String>)>, String> {
    let resource =
        fluent_syntax::parser::parse(source).map_err(|(_, e)| format!("Fluent syntax: {e:?}"))?;
    let mut out = Vec::new();
    for entry in resource.body {
        match entry {
            Entry::Message(m) => {
                let id = m.id.name.to_string();
                let value = m.value.ok_or_else(|| format!("{id}: no value"))?;
                if !m.attributes.is_empty() {
                    return Err(format!("{id}: attributes are not supported"));
                }
                let mut vars = Vec::new();
                pattern(&value, &mut vars);
                out.push((id, vars));
            }
            Entry::Term(t) => return Err(format!("-{}: terms are not supported", t.id.name)),
            Entry::Junk { content } => return Err(format!("unparsed: {content}")),
            _ => {}
        }
    }
    Ok(out)
}

fn pattern(p: &Pattern<&str>, vars: &mut Vec<String>) {
    for e in &p.elements {
        if let PatternElement::Placeable { expression } = e {
            expr(expression, vars);
        }
    }
}

fn expr(e: &Expression<&str>, vars: &mut Vec<String>) {
    match e {
        Expression::Inline(i) => inline(i, vars),
        Expression::Select { selector, variants } => {
            inline(selector, vars);
            for v in variants {
                pattern(&v.value, vars);
            }
        }
    }
}

fn inline(i: &InlineExpression<&str>, vars: &mut Vec<String>) {
    match i {
        InlineExpression::VariableReference { id } if !vars.iter().any(|v| v == id.name) => {
            vars.push(id.name.to_string());
        }
        InlineExpression::Placeable { expression } => expr(expression, vars),
        _ => {}
    }
}
