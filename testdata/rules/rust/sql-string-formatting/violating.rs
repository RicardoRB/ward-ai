fn find(conn: &Connection, name: &str) {
    conn.execute(&format!("DELETE FROM users WHERE name = '{}'", name), []).unwrap();
    let mut statement = conn.prepare(format!("SELECT * FROM users WHERE name = '{}'", name)).unwrap();
}

async fn load(pool: &Pool, table: &str) {
    sqlx::query(&format!("SELECT * FROM {}", table)).fetch_all(pool).await.unwrap();
}

const COLUMNS: &str = "id, name";

struct Store {
    table: String,
}

impl Store {
    fn read(&self, conn: &Connection) {
        conn.prepare(&format!("SELECT * FROM {}", self.table)).unwrap();
    }
}

fn runtime_values(conn: &Connection, pool: &Pool, table: &str, limit: u32) {
    conn.prepare(&format!("SELECT {COLUMNS} FROM {table}")).unwrap();
    conn.prepare(&format!("SELECT {} FROM {}", COLUMNS, table)).unwrap();
    conn.prepare(&format!("SELECT * FROM t LIMIT {limit}")).unwrap();
    conn.prepare(&format!("SELECT * FROM {t}", t = table)).unwrap();
    conn.prepare(&format!("SELECT * FROM {}", table.to_uppercase())).unwrap();
    conn.prepare(&format!("SELECT {COLUMNS:>limit$} FROM t")).unwrap();
    sqlx::query(&format!("SELECT {COLUMNS} FROM {table}")).fetch_all(pool);
}
