//! Translate predicates to the same bound filter tree used by the visual builder.
//! Arbitrary SQL belongs in an editor draft, never in an automatic page request.
use rustgrid_core::{
    DriverDialect, FilterCondition, FilterConjunction as Join, FilterGroup, FilterNode,
    FilterOperator as Op,
};
use sqlparser::{
    ast::{BinaryOperator as B, Expr, UnaryOperator, Value},
    keywords::Keyword,
    parser::Parser,
    tokenizer::Token,
};

pub(crate) fn parse_filter(
    text: &str,
    dialect: DriverDialect,
    columns: &[&str],
) -> Option<Vec<FilterNode>> {
    if text.trim().is_empty() {
        return Some(vec![]);
    }
    let dialect = crate::sql::sqlparser_dialect(dialect);
    let mut parser = Parser::new(&*dialect).try_with_sql(text).ok()?;
    let _ = parser.parse_keyword(Keyword::WHERE);
    let expr = parser.parse_expr().ok()?;
    if parser.peek_token().token != Token::EOF {
        return None;
    }
    Some(vec![node(&expr, columns, Join::And, 0)?])
}

fn literal(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Value(v) => match &v.value {
            Value::SingleQuotedString(s) if !s.trim().is_empty() => Some(s.clone()),
            Value::Number(n, false) => Some(n.clone()),
            _ => None,
        },
        Expr::UnaryOp {
            op: UnaryOperator::Minus,
            expr,
        } if matches!(&**expr,Expr::Value(v) if matches!(&v.value,Value::Number(..))) => {
            Some(format!("-{}", literal(expr)?))
        }
        _ => None,
    }
}

fn node(expr: &Expr, columns: &[&str], join: Join, depth: usize) -> Option<FilterNode> {
    if depth > 32 {
        return None;
    }
    let mut c = FilterCondition {
        conjunction: join,
        ..Default::default()
    };
    let (field, op) = match expr {
        Expr::Nested(inner) => return node(inner, columns, join, depth + 1),
        Expr::BinaryOp { left, op, right } if matches!(op, B::And | B::Or) => {
            let mut group = FilterGroup::new(join);
            group
                .children
                .push(node(left, columns, Join::And, depth + 1)?);
            group.children.push(node(
                right,
                columns,
                if *op == B::And { Join::And } else { Join::Or },
                depth + 1,
            )?);
            return Some(FilterNode::Group(group));
        }
        Expr::BinaryOp { left, op, right } => {
            c.value = literal(right)?;
            (
                left,
                match op {
                    B::Eq => Op::Equal,
                    B::NotEq => Op::NotEqual,
                    B::Lt => Op::LessThan,
                    B::LtEq => Op::LessOrEqual,
                    B::Gt => Op::GreaterThan,
                    B::GtEq => Op::GreaterOrEqual,
                    _ => return None,
                },
            )
        }
        Expr::IsNull(e) => (e, Op::IsNull),
        Expr::IsNotNull(e) => (e, Op::IsNotNull),
        Expr::Between {
            expr,
            negated,
            low,
            high,
        } => {
            c.value = literal(low)?;
            c.value2 = literal(high)?;
            (
                expr,
                if *negated {
                    Op::NotBetween
                } else {
                    Op::Between
                },
            )
        }
        Expr::InList {
            expr,
            list,
            negated,
        } if !list.is_empty() => {
            let values = list.iter().map(literal).collect::<Option<Vec<_>>>()?;
            if values.iter().any(|v| v.trim() != v || v.contains(',')) {
                return None;
            }
            c.value = values.join(",");
            (expr, if *negated { Op::NotInList } else { Op::InList })
        }
        Expr::Like {
            expr,
            negated,
            pattern,
            any: false,
            escape_char: None,
        } => {
            let value = literal(pattern)?;
            let (inner, op) = match (value.starts_with('%'), value.ends_with('%'), negated) {
                (true, true, false) if value.len() > 2 => {
                    (&value[1..value.len() - 1], Op::Contains)
                }
                (true, true, true) if value.len() > 2 => {
                    (&value[1..value.len() - 1], Op::NotContains)
                }
                (true, false, false) => (&value[1..], Op::EndsWith),
                (true, false, true) => (&value[1..], Op::NotEndsWith),
                (false, true, false) => (&value[..value.len() - 1], Op::StartsWith),
                (false, true, true) => (&value[..value.len() - 1], Op::NotStartsWith),
                _ => return None,
            };
            if inner.trim().is_empty() {
                return None;
            }
            c.value = inner.to_string();
            (expr, op)
        }
        _ => return None,
    };
    let Expr::Identifier(id) = &**field else {
        return None;
    };
    c.column = if columns.contains(&id.value.as_str()) {
        id.value.clone()
    } else {
        if id.quote_style.is_some() {
            return None;
        }
        let mut found = columns.iter().filter(|s| s.eq_ignore_ascii_case(&id.value));
        let first = found.next()?.to_string();
        if found.next().is_some() {
            return None;
        }
        first
    };
    c.operator = op;
    Some(FilterNode::Condition(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(s: &str) -> Option<Vec<FilterNode>> {
        parse_filter(s, DriverDialect::Mysql, &["id", "name", "status"])
    }
    #[test]
    fn preserves_groups_operators_and_values() {
        let nodes = parse("WHERE id >= -3 AND (name LIKE '%An%' OR status IS NULL)").unwrap();
        let FilterNode::Group(g) = &nodes[0] else {
            panic!()
        };
        let FilterNode::Condition(c) = &g.children[0] else {
            panic!()
        };
        assert_eq!(c.value, "-3");
        let FilterNode::Group(g) = &g.children[1] else {
            panic!()
        };
        assert_eq!(g.children[1].conjunction(), Join::Or);
        let FilterNode::Condition(c) = &g.children[0] else {
            panic!()
        };
        assert_eq!(c.operator, Op::Contains);
        assert_eq!(c.value, "An");
        assert!(parse("id BETWEEN 1 AND 10 OR status IN ('open','paid')").is_some());
        assert!(parse("  ").unwrap().is_empty());
    }
    #[test]
    fn rejects_partial_or_lossy_conditions() {
        for text in [
            "id=1; DELETE FROM users",
            "unknown=1",
            "id=1 LIMIT 2",
            "id=1 OR 1=1",
            "name IN ('a,b')",
            "id IN (SELECT id FROM t)",
            "name = ''",
            "WHERE",
            "name = NULL",
        ] {
            assert!(parse(text).is_none(), "{text}");
        }
    }
}
