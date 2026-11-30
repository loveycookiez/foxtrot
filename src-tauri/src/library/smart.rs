//! Smart playlist rule evaluation: SmartRules -> parameterized SQL (whitelisted fields/ops).

use rusqlite::params_from_iter;
use rusqlite::types::Value;
use serde_json::Value as Json;

use super::tracks::{like_escape, row_to_track, sort_sql, COLS};
use crate::db::Db;
use crate::error::{now_ms, AppError, AppResult};
use crate::models::{SmartRule, SmartRules, Track};

const DAY_MS: i64 = 86_400_000;

fn as_text(v: &Json) -> String {
    match v {
        Json::String(s) => s.clone(),
        Json::Null => String::new(),
        other => other.to_string().trim_matches('"').to_string(),
    }
}

fn as_num(v: &Json) -> AppResult<f64> {
    match v {
        Json::Number(n) => n.as_f64().ok_or_else(|| AppError::Invalid("bad number".into())),
        Json::String(s) => s
            .trim()
            .parse::<f64>()
            .map_err(|_| AppError::Invalid(format!("not a number: {s}"))),
        Json::Bool(b) => Ok(*b as i64 as f64),
        _ => Err(AppError::Invalid("expected a number".into())),
    }
}

fn as_bool(v: &Json) -> bool {
    match v {
        Json::Bool(b) => *b,
        Json::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
        Json::String(s) => matches!(s.trim().to_lowercase().as_str(), "true" | "1" | "yes"),
        _ => false,
    }
}

fn cmp_op(op: &str) -> AppResult<&'static str> {
    Ok(match op {
        "is" => "=",
        "isNot" => "<>",
        "gt" => ">",
        "lt" => "<",
        _ => return Err(AppError::Invalid(format!("unsupported operator '{op}'"))),
    })
}

/// Translate one rule into a SQL fragment (+ params appended to `ps`).
fn rule_sql(r: &SmartRule, now: i64, ps: &mut Vec<Value>) -> AppResult<String> {
    match r.field.as_str() {
        f @ ("title" | "artist" | "album" | "genre" | "source") => {
            let col = match f {
                "title" => "t.title",
                "artist" => "t.artist",
                "album" => "t.album",
                "genre" => "t.genre",
                _ => "t.source",
            };
            let v = as_text(&r.value);
            let c = format!("COALESCE({col}, '')");
            Ok(match r.op.as_str() {
                "contains" | "notContains" | "startsWith" => {
                    let mut pat = like_escape(&v);
                    if r.op == "startsWith" {
                        pat = pat.trim_start_matches('%').to_string();
                        pat = format!("{}%", pat.trim_end_matches('%'));
                    }
                    ps.push(Value::Text(pat));
                    let neg = if r.op == "notContains" { "NOT " } else { "" };
                    format!("{c} {neg}LIKE ? ESCAPE '\\'")
                }
                "is" | "isNot" => {
                    ps.push(Value::Text(v));
                    let op = if r.op == "is" { "=" } else { "<>" };
                    format!("{c} {op} ? COLLATE NOCASE")
                }
                other => return Err(AppError::Invalid(format!("unsupported operator '{other}' for {f}"))),
            })
        }
        f @ ("year" | "playCount" | "skipCount" | "durationSec") => {
            let col = match f {
                "year" => "COALESCE(t.year, 0)",
                "playCount" => "t.play_count",
                "skipCount" => "t.skip_count",
                _ => "(t.duration_ms / 1000.0)",
            };
            let op = cmp_op(&r.op)?;
            ps.push(Value::Real(as_num(&r.value)?));
            Ok(format!("{col} {op} ?"))
        }
        "favorite" => {
            let want = as_bool(&r.value);
            let eq = match r.op.as_str() {
                "is" => want,
                "isNot" => !want,
                other => return Err(AppError::Invalid(format!("unsupported operator '{other}' for favorite"))),
            };
            Ok(format!("t.favorite = {}", eq as i32))
        }
        "addedDaysAgo" => {
            let cutoff = now - (as_num(&r.value)? * DAY_MS as f64) as i64;
            ps.push(Value::Integer(cutoff));
            Ok(match r.op.as_str() {
                // "less than N days ago" = newer than the cutoff
                "lt" => "t.added_at > ?".into(),
                "gt" => "t.added_at < ?".into(),
                "is" => {
                    ps.push(Value::Integer(cutoff + DAY_MS));
                    "(t.added_at >= ? AND t.added_at < ?)".into()
                }
                other => return Err(AppError::Invalid(format!("unsupported operator '{other}' for addedDaysAgo"))),
            })
        }
        "lastPlayedDaysAgo" => {
            let cutoff = now - (as_num(&r.value)? * DAY_MS as f64) as i64;
            ps.push(Value::Integer(cutoff));
            Ok(match r.op.as_str() {
                "lt" => "(t.last_played IS NOT NULL AND t.last_played > ?)".into(),
                // never played counts as "long ago"
                "gt" => "(t.last_played IS NULL OR t.last_played < ?)".into(),
                other => return Err(AppError::Invalid(format!("unsupported operator '{other}' for lastPlayedDaysAgo"))),
            })
        }
        other => Err(AppError::Invalid(format!("unknown smart rule field '{other}'"))),
    }
}

/// Build the full SELECT for the rules (without executing).
pub fn build_sql(rules: &SmartRules, now: i64) -> AppResult<(String, Vec<Value>)> {
    let mut ps = Vec::new();
    let mut parts = Vec::new();
    for r in &rules.rules {
        parts.push(format!("({})", rule_sql(r, now, &mut ps)?));
    }
    let mut sql = format!("SELECT {COLS} FROM tracks t");
    if !parts.is_empty() {
        let joiner = if rules.match_all { " AND " } else { " OR " };
        sql.push_str(" WHERE ");
        sql.push_str(&parts.join(joiner));
    }
    sql.push_str(" ORDER BY ");
    sql.push_str(sort_sql(rules.sort));
    if let Some(l) = rules.limit {
        sql.push_str(" LIMIT ?");
        ps.push(Value::Integer(l as i64));
    }
    Ok((sql, ps))
}

pub fn evaluate(db: &Db, rules: &SmartRules) -> AppResult<Vec<Track>> {
    let (sql, ps) = build_sql(rules, now_ms())?;
    db.with(|c| {
        let mut st = c.prepare(&sql)?;
        let rows = st.query_map(params_from_iter(ps.iter()), row_to_track)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::tracks;
    use crate::models::{NewTrack, TrackSort};
    use serde_json::json;

    fn rule(field: &str, op: &str, value: Json) -> SmartRule {
        SmartRule { field: field.into(), op: op.into(), value }
    }

    #[test]
    fn sql_is_parameterized() {
        let rules = SmartRules {
            match_all: true,
            rules: vec![rule("title", "contains", json!("a'; DROP TABLE tracks;--")), rule("playCount", "gt", json!(3))],
            sort: TrackSort::PlayCount,
            limit: Some(10),
        };
        let (sql, ps) = build_sql(&rules, 1_000_000_000_000).unwrap();
        assert!(!sql.contains("DROP"));
        assert_eq!(ps.len(), 3);
        assert!(sql.contains(" AND "));
        assert!(sql.ends_with("LIMIT ?"));
        assert!(build_sql(&SmartRules { rules: vec![rule("evil; --", "is", json!(1))], ..Default::default() }, 0).is_err());
        assert!(build_sql(&SmartRules { rules: vec![rule("title", "gt", json!(1))], ..Default::default() }, 0).is_err());
    }

    #[test]
    fn evaluation() {
        let db = Db::open_in_memory().unwrap();
        let mk = |t: &str, p: &str| NewTrack { title: t.into(), artist: "A".into(), path: p.into(), format: "mp3".into(), ..Default::default() };
        let a = tracks::insert(&db, &mk("One", "1")).unwrap();
        let _b = tracks::insert(&db, &mk("Two", "2")).unwrap();
        db.with(|c| {
            c.execute("UPDATE tracks SET play_count = 5, favorite = 1 WHERE id = ?1", [a])?;
            Ok(())
        })
        .unwrap();
        let r = SmartRules { match_all: true, rules: vec![rule("playCount", "gt", json!(0))], ..Default::default() };
        assert_eq!(evaluate(&db, &r).unwrap().len(), 1);
        let r = SmartRules { match_all: true, rules: vec![rule("playCount", "is", json!(0))], ..Default::default() };
        assert_eq!(evaluate(&db, &r).unwrap().len(), 1);
        let r = SmartRules { match_all: true, rules: vec![rule("favorite", "is", json!(true))], ..Default::default() };
        assert_eq!(evaluate(&db, &r).unwrap()[0].id, a);
        let r = SmartRules { match_all: true, rules: vec![rule("addedDaysAgo", "lt", json!(30))], ..Default::default() };
        assert_eq!(evaluate(&db, &r).unwrap().len(), 2);
        let r = SmartRules {
            match_all: false,
            rules: vec![rule("title", "startsWith", json!("tw")), rule("title", "is", json!("one"))],
            ..Default::default()
        };
        assert_eq!(evaluate(&db, &r).unwrap().len(), 2);
    }
}
