fn find(conn: &Connection, name: &str) {
    conn.execute("DELETE FROM users WHERE name = ?1", [name]).unwrap();
    let text = format!("{}", name);
    conn.execute_batch("PRAGMA journal_mode = WAL;").unwrap();
    println!("{}", format!("SELECT {}", name));
}

// conn.execute(&format!("DELETE FROM users WHERE name = '{}'", name), []);
const NOTE: &str = "conn.execute(&format!(\"DELETE FROM users\"), [])";

const COLUMNS: &str = "id, name";
const LIMIT: u32 = 10;
static TABLE: &str = "users";

mod schema {
    pub const USERS: &str = "users";
}

fn fixed_statements(conn: &Connection, pool: &Pool) {
    let sql = format!("SELECT {COLUMNS} FROM t LIMIT {LIMIT}");
    conn.prepare(&sql).unwrap();
    conn.prepare(&format!("SELECT {} FROM t", COLUMNS)).unwrap();
    conn.prepare(&format!("SELECT {COLUMNS} FROM {TABLE} LIMIT {LIMIT}")).unwrap();
    conn.prepare(format!("SELECT * FROM t LIMIT {}", 10)).unwrap();
    conn.execute(&format!("DELETE FROM {}", schema::USERS), []).unwrap();
    conn.execute(&format!("DELETE FROM {t}", t = TABLE), []).unwrap();
    conn.execute(&format!("SELECT '{{braces}}' FROM {TABLE}"), []).unwrap();
    conn.execute(&format!("SELECT {:>1$} FROM t", COLUMNS, 8), []).unwrap();
    conn.execute(&format!("SELECT {COLUMNS:>LIMIT$} FROM t"), []).unwrap();
    conn.execute(&format!("SELECT * FROM t"), []).unwrap();
    sqlx::query(&format!("SELECT {COLUMNS} FROM {TABLE}")).fetch_all(pool);
}
