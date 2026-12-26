use crate::model::{AttemptRecord, DomainStats, RuleStats, TestSessionRecord};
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

fn table_has_column(conn: &Connection, table: &str, column: &str) -> bool {
    let sql = format!("PRAGMA table_info({})", table);
    let Ok(mut stmt) = conn.prepare(&sql) else {
        return false;
    };
    let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(1)) else {
        return false;
    };
    rows.flatten().any(|name| name == column)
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
                domain TEXT NOT NULL DEFAULT 'matrix',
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
                domain TEXT NOT NULL DEFAULT 'matrix',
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
        if !table_has_column(&conn, "attempts", "domain") {
            conn.execute(
                "ALTER TABLE attempts ADD COLUMN domain TEXT NOT NULL DEFAULT 'matrix'",
                [],
            )?;
        }
        if !table_has_column(&conn, "test_sessions", "domain") {
            conn.execute(
                "ALTER TABLE test_sessions ADD COLUMN domain TEXT NOT NULL DEFAULT 'matrix'",
                [],
            )?;
        }
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_attempts_domain ON attempts(domain)",
            [],
        )?;
        Ok(Self { conn })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_attempt(
        &self,
        item_id: &str,
        domain: &str,
        bank_id: &str,
        rule_category: &str,
        mode: &str,
        session_id: Option<i64>,
        selected_index: usize,
        correct_index: usize,
        is_correct: bool,
        elapsed_ms: u64,
        hints_used: u32,
    ) -> Result<()> {
        let corr = if is_correct { 1 } else { 0 };
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO attempts (item_id, domain, bank_id, rule_category, mode, session_id, selected_index, correct_index, is_correct, elapsed_ms, hints_used, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                item_id,
                domain,
                bank_id,
                rule_category,
                mode,
                session_id,
                selected_index as i64,
                correct_index as i64,
                corr,
                elapsed_ms as i64,
                hints_used as i64,
                now
            ],
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_test_session(
        &self,
        preset_name: &str,
        domain: &str,
        bank_id: &str,
        total_items: usize,
        correct_items: usize,
        elapsed_ms: u64,
        time_limit_ms: u64,
        norm_expected_correct: Option<f32>,
    ) -> Result<i64> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO test_sessions (preset_name, domain, bank_id, total_items, correct_items, elapsed_ms, time_limit_ms, norm_expected_correct, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                preset_name,
                domain,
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

    pub fn get_domain_stats(&self) -> Vec<DomainStats> {
        let mut stmt = match self.conn.prepare(
            "SELECT domain, COUNT(*), SUM(is_correct), AVG(elapsed_ms),
                    COUNT(DISTINCT CASE WHEN is_correct = 1 THEN item_id END)
             FROM attempts
             GROUP BY domain
             ORDER BY (CAST(SUM(is_correct) AS REAL) / COUNT(*)) ASC, COUNT(*) DESC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map([], |row| {
            Ok(DomainStats {
                domain: row.get(0)?,
                attempts: row.get::<_, i64>(1)? as usize,
                correct: row.get::<_, i64>(2)? as usize,
                avg_ms: row.get::<_, f64>(3).unwrap_or(0.0),
                unique_mastered: row.get::<_, i64>(4)? as usize,
            })
        })
        .map(|iter| iter.filter_map(|r| r.ok()).collect())
        .unwrap_or_default()
    }

    pub fn get_rule_stats(&self, domain_filter: Option<&str>) -> Vec<RuleStats> {
        let (sql, bind) = match domain_filter {
            Some(d) => (
                "SELECT domain, rule_category, COUNT(*), SUM(is_correct), AVG(elapsed_ms)
                 FROM attempts
                 WHERE domain = ?1
                 GROUP BY domain, rule_category
                 ORDER BY (CAST(SUM(is_correct) AS REAL) / COUNT(*)) ASC, COUNT(*) DESC",
                Some(d),
            ),
            None => (
                "SELECT domain, rule_category, COUNT(*), SUM(is_correct), AVG(elapsed_ms)
                 FROM attempts
                 GROUP BY domain, rule_category
                 ORDER BY (CAST(SUM(is_correct) AS REAL) / COUNT(*)) ASC, COUNT(*) DESC",
                None,
            ),
        };
        let mut stmt = match self.conn.prepare(sql) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let mapper = |row: &rusqlite::Row| {
            Ok(RuleStats {
                domain: row.get(0)?,
                rule_category: row.get(1)?,
                attempts: row.get::<_, i64>(2)? as usize,
                correct: row.get::<_, i64>(3)? as usize,
                avg_ms: row.get::<_, f64>(4).unwrap_or(0.0),
            })
        };
        match bind {
            Some(d) => stmt
                .query_map(params![d], mapper)
                .map(|iter| iter.filter_map(|r| r.ok()).collect())
                .unwrap_or_default(),
            None => stmt
                .query_map([], mapper)
                .map(|iter| iter.filter_map(|r| r.ok()).collect())
                .unwrap_or_default(),
        }
    }

    pub fn get_test_sessions(&self) -> Vec<TestSessionRecord> {
        let mut stmt = match self.conn.prepare(
            "SELECT id, preset_name, domain, bank_id, total_items, correct_items, elapsed_ms, time_limit_ms, norm_expected_correct, created_at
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
                domain: row.get(2)?,
                bank_id: row.get(3)?,
                total_items: row.get::<_, i64>(4)? as usize,
                correct_items: row.get::<_, i64>(5)? as usize,
                elapsed_ms: row.get::<_, i64>(6)? as u64,
                time_limit_ms: row.get::<_, i64>(7)? as u64,
                norm_expected_correct: row.get::<_, Option<f64>>(8)?.map(|v| v as f32),
                created_at: row.get(9)?,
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
            "SELECT id, item_id, domain, bank_id, rule_category, mode, session_id, selected_index, correct_index, is_correct, elapsed_ms, hints_used, created_at
             FROM attempts ORDER BY id DESC LIMIT ?1",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map(params![limit as i64], |r| {
            Ok(AttemptRecord {
                id: r.get(0)?,
                item_id: r.get(1)?,
                domain: r.get(2)?,
                bank_id: r.get(3)?,
                rule_category: r.get(4)?,
                mode: r.get(5)?,
                session_id: r.get(6)?,
                selected_index: r.get::<_, i64>(7)? as usize,
                correct_index: r.get::<_, i64>(8)? as usize,
                is_correct: r.get::<_, i64>(9)? != 0,
                elapsed_ms: r.get::<_, i64>(10)? as u64,
                hints_used: r.get::<_, i64>(11)? as u32,
                created_at: r.get(12)?,
            })
        })
        .map(|iter| iter.filter_map(|r| r.ok()).collect())
        .unwrap_or_default()
    }

    pub fn get_recent_accuracy(&self, domain: Option<&str>, limit: usize) -> Option<f32> {
        let sql = if domain.is_some() {
            "SELECT AVG(is_correct) FROM (SELECT is_correct FROM attempts WHERE domain = ?1 ORDER BY id DESC LIMIT ?2)"
        } else {
            "SELECT AVG(is_correct) FROM (SELECT is_correct FROM attempts ORDER BY id DESC LIMIT ?1)"
        };
        let res: rusqlite::Result<Option<f64>> = match domain {
            Some(d) => self.conn.query_row(sql, params![d, limit as i64], |r| r.get(0)),
            None => self.conn.query_row(sql, params![limit as i64], |r| r.get(0)),
        };
        res.ok().flatten().map(|v| v as f32)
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

    pub fn get_overall_summary(&self, domain_filter: Option<&str>) -> OverallSummary {
        let (total_attempts, total_correct, avg_ms) = match domain_filter {
            Some(d) => self
                .conn
                .query_row(
                    "SELECT COUNT(*), COALESCE(SUM(is_correct), 0), COALESCE(AVG(elapsed_ms), 0.0) FROM attempts WHERE domain = ?1",
                    params![d],
                    |r| {
                        Ok((
                            r.get::<_, i64>(0)? as usize,
                            r.get::<_, i64>(1)? as usize,
                            r.get::<_, f64>(2)?,
                        ))
                    },
                )
                .unwrap_or((0, 0, 0.0)),
            None => self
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
                .unwrap_or((0, 0, 0.0)),
        };

        let (unique_items_attempted, unique_items_mastered) = match domain_filter {
            Some(d) => self
                .conn
                .query_row(
                    "SELECT COUNT(DISTINCT item_id), COUNT(DISTINCT CASE WHEN is_correct = 1 THEN item_id END) FROM attempts WHERE domain = ?1",
                    params![d],
                    |r| Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as usize)),
                )
                .unwrap_or((0, 0)),
            None => {
                let hist = self.get_item_history_map();
                (hist.len(), hist.values().filter(|(_, c)| *c > 0).count())
            }
        };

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
        let tmp = std::env::temp_dir().join(format!("brain_train_db_{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        let db = Storage::open(&tmp).unwrap();
        db.record_attempt(
            "sandia:A1_1",
            "matrix",
            "sandia",
            "1-Relation",
            "learn",
            None,
            5,
            5,
            true,
            4200,
            0,
        )
        .unwrap();
        db.record_attempt(
            "rat:001",
            "word_insight",
            "rat_144",
            "Compound Remote Associates",
            "learn",
            None,
            0,
            1,
            false,
            8100,
            1,
        )
        .unwrap();
        let stats = db.get_rule_stats(None);
        assert_eq!(stats.len(), 2);
        assert_eq!(stats[0].rule_category, "Compound Remote Associates");
        let dom_stats = db.get_domain_stats();
        assert_eq!(dom_stats.len(), 2);
        let missed = db.get_missed_item_ids();
        assert!(missed.contains("rat:001"));
        assert!(!missed.contains("sandia:A1_1"));
        let _ = std::fs::remove_file(&tmp);
    }
}
