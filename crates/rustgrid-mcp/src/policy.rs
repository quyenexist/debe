use crate::profiles::Reply;
use sqlparser::{
    ast::Statement,
    dialect::MySqlDialect,
    parser::Parser,
    tokenizer::{Token, Tokenizer, Whitespace},
};

pub fn ident(name: &str) -> Reply<String> {
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err("Invalid identifier".into());
    }
    Ok(format!("`{}`", name.replace('`', "``")))
}

// Reject syntax whose interpretation depends on session modes. The prepared
// protocol and a read-only database grant are independent of this filter.
pub fn check(sql: &str, pg: bool) -> Reply<()> {
    let error = "Expected one plain SELECT or WITH ... SELECT without comments, variables, locks or unsafe functions";
    if sql.len() > 16384
        || sql.contains(['\\', '"', '@', '\0'])
        || sql.contains("/*")
        || sql.contains("--")
        || sql.contains('#')
    {
        return Err(error.into());
    }
    let dialect: &dyn sqlparser::dialect::Dialect = if pg {
        &sqlparser::dialect::PostgreSqlDialect {}
    } else {
        &MySqlDialect {}
    };
    if pg && sql.contains(['$', '`']) {
        return Err(error.into());
    }
    let tokens = Tokenizer::new(dialect, sql).tokenize().map_err(|_| error)?;
    let tokens: Vec<_> = tokens
        .iter()
        .filter(|t| {
            !matches!(
                t,
                Token::Whitespace(Whitespace::Space | Whitespace::Newline | Whitespace::Tab)
            )
        })
        .collect();
    if !matches!(tokens.first(),Some(Token::Word(w)) if w.quote_style.is_none() && matches!(w.value.to_ascii_uppercase().as_str(),"SELECT"|"WITH"))
    {
        return Err(error.into());
    }
    for (i, t) in tokens.iter().enumerate() {
        match t {
            Token::SemiColon if i + 1 == tokens.len() => continue,
            Token::Whitespace(_) | Token::SemiColon | Token::Placeholder(_) => {
                return Err(error.into());
            }
            Token::Word(w) => {
                let word = w.value.to_ascii_uppercase();
                if w.quote_style.is_none()
                    && matches!(
                        word.as_str(),
                        "INTO"
                            | "FOR"
                            | "LOCK"
                            | "PROCEDURE"
                            | "OUTFILE"
                            | "DUMPFILE"
                            | "UPDATE"
                            | "DELETE"
                            | "INSERT"
                            | "REPLACE"
                            | "SET"
                            | "CALL"
                            | "DO"
                            | "ANALYZE"
                            | "SQL_CALC_FOUND_ROWS"
                    )
                {
                    return Err(error.into());
                }
                if matches!(tokens.get(i + 1), Some(Token::LParen))
                    && (w.quote_style.is_some()
                        || (i > 0 && matches!(tokens[i - 1], Token::Period))
                        || !FUNCTIONS.split_ascii_whitespace().any(|s| s == word))
                {
                    return Err(error.into());
                }
            }
            _ => {}
        }
    }
    let stmts = Parser::parse_sql(dialect, sql).map_err(|_| error)?;
    if !matches!(stmts.as_slice(), [Statement::Query(_)]) {
        return Err(error.into());
    }
    Ok(())
}

const FUNCTIONS:&str = "SELECT AS FROM JOIN ON AND OR NOT IN EXISTS WHERE HAVING BY OVER DISTINCT WHEN THEN ELSE UNION ALL CASE
COUNT SUM AVG MIN MAX ABS ROUND CEIL FLOOR MOD COALESCE NULLIF IF IFNULL CAST CONVERT DECIMAL CHAR
CONCAT CONCAT_WS GROUP_CONCAT LENGTH CHAR_LENGTH LOWER UPPER LEFT RIGHT SUBSTRING TRIM
JSON_EXTRACT JSON_UNQUOTE JSON_LENGTH JSON_TYPE JSON_KEYS JSON_CONTAINS JSON_VALID JSON_PRETTY
DATE DATE_FORMAT DATEDIFF DATE_SUB DATE_ADD YEAR MONTH DAY NOW CURDATE CURRENT_TIMESTAMP UNIX_TIMESTAMP FROM_UNIXTIME
CURRENT_DATABASE PG_BACKEND_PID JSONB_TYPEOF CONNECTION_ID DATABASE VERSION ROW_NUMBER RANK DENSE_RANK LAG LEAD";

#[test]
fn select_policy() {
    for s in [
        "SELECT 1;",
        "WITH x AS (SELECT 1) SELECT * FROM x",
        "select count(*) from t where id in (1,2)",
        "SELECT JSON_EXTRACT(doc, '$.id') FROM t",
    ] {
        assert!(check(s, false).is_ok(), "{s}");
    }
    for s in [
        "",
        "DELETE FROM t",
        "SET x=1",
        "SELECT 1; UPDATE t SET x=1",
        "WITH x AS (SELECT 1) DELETE FROM t",
        "SELECT * FROM t FOR UPDATE",
        "SELECT 1 INTO OUTFILE 'x'",
        "SELECT @a:=1",
        "SELECT SLEEP(1)",
        "SELECT LOAD_FILE('x')",
        "SELECT db.count(1)",
        "SELECT 1 /* comment */",
        "SELECT 1 LOCK IN SHARE MODE",
        "SELECT `fn`()",
    ] {
        assert!(check(s, false).is_err(), "{s}");
    }
    assert_eq!(ident("a`b").unwrap(), "`a``b`");
}
