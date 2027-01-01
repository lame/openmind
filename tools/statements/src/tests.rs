use super::*;

fn one(place: &str, sqlite: &str, postgres: Option<&str>) -> Statement {
    Statement {
        place: place.to_owned(),
        sqlite: sqlite.to_owned(),
        postgres: postgres.map(str::to_owned),
        is_step: false,
    }
}

#[test]
fn finds_sql_in_functions_and_constants_with_their_place() {
    let source = r#"
        mod repos {
            const ALL: &str = "
                SELECT 1";
            static LIST: &[&str] = &["DELETE FROM a", "WITH b AS (SELECT 1) SELECT * FROM b"];
            impl Repo {
                fn add(&self) { self.run("INSERT INTO a VALUES (?)", &[]); }
            }
            fn add() -> &'static str { match 1 { 1 => "UPDATE a SET b = 1", _ => "other words" } }
        }"#;
    assert_eq!(
        find(source).unwrap(),
        [
            one("repos::ALL", "\n                SELECT 1", None),
            one("repos::LIST", "DELETE FROM a", None),
            one("repos::LIST", "WITH b AS (SELECT 1) SELECT * FROM b", None),
            one("repos::add", "INSERT INTO a VALUES (?)", None),
            one("repos::add", "UPDATE a SET b = 1", None),
        ]
    );
}

#[test]
fn leaves_out_what_is_no_statement() {
    let source = r#"
        /// SELECT 1
        #[doc = "SELECT 2"]
        macro_rules! part { () => { "SELECT 3" }; }
        fn say() { log("SELECT"); log("Selected ones"); log("with_role"); log("-- SELECT 1"); log("/* SELECT 1"); }"#;
    assert_eq!(find(source).unwrap(), []);
}

/// As the compiler writes out `two_texts!`.
#[test]
fn keeps_the_two_texts_of_one_statement_together() {
    let source = r#"
        fn add() { tx.run({ const _: &str = "SELECT 2"; "SELECT 1" }, &[]); }
        fn other() { const _: &str = "SELECT 2"; tx.run("SELECT 1"); }"#;
    assert_eq!(
        find(source).unwrap(),
        [
            one("add", "SELECT 1", Some("SELECT 2")),
            one("other::_", "SELECT 2", None),
            one("other", "SELECT 1", None),
        ]
    );
}

#[test]
fn finds_a_statement_in_small_letters_and_after_a_comment_or_bracket() {
    for sql in [
        "insert into a values (1)",
        "-- Why; and how.\n  -- More.\nDELETE FROM a",
        "/* why */ DELETE FROM a",
        "(SELECT 1)",
        "SELECT(1)",
    ] {
        let source = format!("fn add() {{ run({sql:?}); }}");
        assert_eq!(find(&source).unwrap(), [one("add", sql, None)]);
    }
}

#[test]
fn says_which_text_is_a_step() {
    let source = r#"const ALL: &[Migration] =
        &[Migration { name: "a", sql: "-- One.\nCREATE TABLE a (b)" }];"#;
    let step = Statement {
        is_step: true,
        ..one("ALL", "-- One.\nCREATE TABLE a (b)", None)
    };
    assert_eq!(find(source).unwrap(), [step]);
}
