use crate::model::{AttemptRecord, RuleStats, TestSessionRecord};
use anyhow::Result;
use chrono::Utc;
use rusqlite::{params, Connection};
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub struct Storage {
    conn: Connection,
}

#[derive(Debug, Clone, Default)]
pub struct OverallSummary {
    pub total_attempts: usize,
    pub total_correct: usize,
    pub avg_ms: f64,
    pub unique_items_attempted: usize,
    pub unique_items_mastered: usize,
}

impl Storage {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS test_sessions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                preset_name TEXT NOT NULL,
                bank_id TEXT NOT NULL,
                total_items INTEGER NOT NULL,
                correct_items INTEGER NOT NULL,
                elapsed_ms INTEGER NOT NULL,
                time_limit_ms INTEGER NOT NULL,
                norm_expected_correct REAL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS attempts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                item_id TEXT NOT NULL,
                bank_id TEXT NOT NULL,
                rule_category TEXT NOT NULL,
                mode TEXT NOT NULL,
                session_id INTEGER,
                selected_index INTEGER NOT NULL,
                correct_index INTEGER NOT NULL,
                is_correct INTEGER NOT NULL,
                elapsed_ms INTEGER NOT NULL,
                hints_used INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_attempts_item ON attempts(item_id);
            CREATE INDEX IF NOT EXISTS idx_attempts_rule ON attempts(rule_category);

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            "#,
        )?;
        Ok(Self { conn })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_attempt(
        &self,
        item_id: &str,
        bank_id: &str,
        rule_category: &str,
        mode: &str,
        session_id: Option<i64>,
        selected_index: usize,
        correct_index: usize,
        elapsed_ms: u64,
        hints_used: u32,
    ) -> Result<()> {
        let is_correct = if selected_index == correct_index { 1 } else { 0 };
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO attempts (item_id, bank_id, rule_category, mode, session_id, selected_index, correct_index, is_correct, elapsed_ms, hints_used, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                item_id,
                bank_id,
                rule_category,
                mode,
                session_id,
                selected_index as i64,
                correct_index as i64,
                is_correct,
                elapsed_ms as i64,
                hints_used as i64,
                now
            ],
        )?;
        Ok(())
    }

    pub fn record_test_session(
        &self,
        preset_name: &str,
        bank_id: &str,
        total_items: usize,
        correct_items: usize,
        elapsed_ms: u64,
        time_limit_ms: u64,
        norm_expected_correct: Option<f32>,
    ) -> Result<i64> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO test_sessions (preset_name, bank_id, total_items, correct_items, elapsed_ms, time_limit_ms, norm_expected_correct, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                preset_name,
                bank_id,
                total_items as i64,
                correct_items as i64,
                elapsed_ms as i64,
                time_limit_ms as i64,
                norm_expected_correct.map(|v| v as f64),
                now
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |r| r.get::<_, String>(0),
            )
            .ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_rule_stats(&self) -> Vec<RuleStats> {
        let mut stmt = match self.conn.prepare(
            "SELECT rule_category, COUNT(*), SUM(is_correct), AVG(elapsed_ms)
             FROM attempts
             GROUP BY rule_category
             ORDER BY (CAST(SUM(is_correct) AS REAL) / COUNT(*)) ASC, COUNT(*) DESC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map([], |row| {
            Ok(RuleStats {
                rule_category: row.get(0)?,
                attempts: row.get::<_, i64>(1)? as usize,
                correct: row.get::<_, i64>(2)? as usize,
                avg_ms: row.get::<_, f64>(3).unwrap_or(0.0),
            })
        })
        .map(|iter| iter.filter_map(|r| r.ok()).collect())
        .unwrap_or_default()
    }

    pub fn get_test_sessions(&self) -> Vec<TestSessionRecord> {
        let mut stmt = match self.conn.prepare(
            "SELECT id, preset_name, bank_id, total_items, correct_items, elapsed_ms, time_limit_ms, norm_expected_correct, created_at
             FROM test_sessions
             ORDER BY id ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map([], |row| {
            Ok(TestSessionRecord {
                id: row.get(0)?,
                preset_name: row.get(1)?,
                bank_id: row.get(2)?,
                total_items: row.get::<_, i64>(3)? as usize,
                correct_items: row.get::<_, i64>(4)? as usize,
                elapsed_ms: row.get::<_, i64>(5)? as u64,
                time_limit_ms: row.get::<_, i64>(6)? as u64,
                norm_expected_correct: row.get::<_, Option<f64>>(7)?.map(|v| v as f32),
                created_at: row.get(8)?,
            })
        })
        .map(|iter| iter.filter_map(|r| r.ok()).collect())
        .unwrap_or_default()
    }

    pub fn get_missed_item_ids(&self) -> HashSet<String> {
        let mut stmt = match self.conn.prepare(
            "SELECT a.item_id, a.is_correct
             FROM attempts a
             INNER JOIN (
                 SELECT item_id, MAX(id) AS max_id FROM attempts GROUP BY item_id
             ) latest ON a.id = latest.max_id",
        ) {
            Ok(s) => s,
            Err(_) => return HashSet::new(),
        };
        let mut out = HashSet::new();
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
            for r in rows.flatten() {
                if r.1 == 0 {
                    out.insert(r.0);
                }
            }
        }
        out
    }

    #[allow(dead_code)]
    pub fn get_recent_attempts(&self, limit: usize) -> Vec<AttemptRecord> {
        let mut stmt = match self.conn.prepare(
            "SELECT id, item_id, bank_id, rule_category, mode, session_id, selected_index, correct_index, is_correct, elapsed_ms, hints_used, created_at
             FROM attempts ORDER BY id DESC LIMIT ?1",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map(params![limit as i64], |r| {
            Ok(AttemptRecord {
                id: r.get(0)?,
                item_id: r.get(1)?,
                bank_id: r.get(2)?,
                rule_category: r.get(3)?,
                mode: r.get(4)?,
                session_id: r.get(5)?,
                selected_index: r.get::<_, i64>(6)? as usize,
                correct_index: r.get::<_, i64>(7)? as usize,
                is_correct: r.get::<_, i64>(8)? != 0,
                elapsed_ms: r.get::<_, i64>(9)? as u64,
                hints_used: r.get::<_, i64>(10)? as u32,
                created_at: r.get(11)?,
            })
        })
        .map(|iter| iter.filter_map(|r| r.ok()).collect())
        .unwrap_or_default()
    }

    pub fn get_item_history_map(&self) -> HashMap<String, (usize, usize)> {
        let mut stmt = match self.conn.prepare(
            "SELECT item_id, COUNT(*), SUM(is_correct) FROM attempts GROUP BY item_id",
        ) {
            Ok(s) => s,
            Err(_) => return HashMap::new(),
        };
        let mut map = HashMap::new();
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)? as usize,
                r.get::<_, i64>(2)? as usize,
            ))
        }) {
            for (id, total, corr) in rows.flatten() {
                map.insert(id, (total, corr));
            }
        }
        map
    }

    pub fn get_overall_summary(&self) -> OverallSummary {
        let (total_attempts, total_correct, avg_ms) = self
            .conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(is_correct), 0), COALESCE(AVG(elapsed_ms), 0.0) FROM attempts",
                [],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)? as usize,
                        r.get::<_, i64>(1)? as usize,
                        r.get::<_, f64>(2)?,
                    ))
                },
            )
            .unwrap_or((0, 0, 0.0));

        let hist = self.get_item_history_map();
        let unique_items_attempted = hist.len();
        let unique_items_mastered = hist.values().filter(|(_, c)| *c > 0).count();

        OverallSummary {
            total_attempts,
            total_correct,
            avg_ms,
            unique_items_attempted,
            unique_items_mastered,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_attempts_notes_and_stats() {
        let tmp = std::env::temp_dir().join(format!("matrix_test_db_{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        let db = Storage::open(&tmp).unwrap();
        db.record_attempt("sandia:A1_1", "sandia", "1-Relation", "learn", None, 5, 5, 4200, 0)
            .unwrap();
        db.record_attempt("sandia:X_1", "sandia", "Logic (AND/OR/XOR)", "learn", None, 2, 4, 8100, 1)
            .unwrap();
        let stats = db.get_rule_stats();
        assert_eq!(stats.len(), 2);
        assert_eq!(stats[0].rule_category, "Logic (AND/OR/XOR)");
        let missed = db.get_missed_item_ids();
        assert!(missed.contains("sandia:X_1"));
        assert!(!missed.contains("sandia:A1_1"));
        let _ = std::fs::remove_file(&tmp);
    }
}
