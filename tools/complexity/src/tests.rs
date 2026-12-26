//! What counts as a branch, and what does not.

use super::measure;

fn of(body: &str) -> u32 {
    let functions = measure(&format!("fn f() {{ {body} }}")).unwrap();
    functions[0].complexity
}

#[test]
fn a_straight_function_is_one() {
    assert_eq!(of("a(); b()?; c.d().e()"), 1);
}

#[test]
fn each_branch_adds_one() {
    for (body, expected) in [
        ("if a { b() }", 2),
        ("if a { b() } else { c() }", 2),
        ("if a { b() } else if c { d() } else { e() }", 3),
        ("if a && b || c { d() }", 4),
        ("for a in b { c() }", 2),
        ("while a { b() }", 2),
        ("loop { a() }", 2),
        ("let Some(a) = b else { return };", 2),
        ("let a = b.map(|c| if c { 1 } else { 2 });", 2),
    ] {
        assert_eq!(of(body), expected, "{body}");
    }
}

#[test]
fn a_table_of_values_or_single_calls_adds_nothing() {
    assert_eq!(
        of("match a { 1 => b, 2 => c(d), 3 => { e() } 4 => {} _ => f { g } }"),
        1
    );
}

#[test]
fn an_arm_with_logic_adds_one_beside_its_own_branches() {
    assert_eq!(of("match a { 1 => { b(); c() } _ => d }"), 2);
    assert_eq!(of("match a { 1 => if b { c } else { d }, _ => e }"), 3);
    assert_eq!(of("match a { x if x > 1 => b, _ => c }"), 2);
    assert_eq!(of("match a { 1 => match b { 2 => c, _ => d }, _ => e }"), 2);
}

#[test]
fn finds_functions_in_every_place_and_keeps_them_apart() {
    let source = "
fn outer() { fn inner() { if a { b() } } inner() }
impl T { fn method(&self) { while a {} } }
trait U { fn given(&self) { loop {} } fn needed(&self); }
mod m { fn nested() {} }";
    let found: Vec<_> = measure(source)
        .unwrap()
        .into_iter()
        .map(|function| (function.name, function.line, function.complexity))
        .collect();
    let expected = [
        ("outer", 2, 1),
        ("inner", 2, 2),
        ("method", 3, 2),
        ("given", 4, 2),
        ("nested", 5, 1),
    ];
    assert_eq!(
        found,
        expected.map(|(name, line, count)| (name.to_owned(), line, count))
    );
}

#[test]
fn text_that_is_not_rust_is_an_error() {
    assert!(measure("fn (").is_err());
}
