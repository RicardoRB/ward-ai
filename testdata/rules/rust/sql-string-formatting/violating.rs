fn find(conn: &Connection, name: &str) {
    conn.execute(&format!("DELETE FROM users WHERE name = '{}'", name), []).unwrap();
    let mut statement = conn.prepare(format!("SELECT * FROM users WHERE name = '{}'", name)).unwrap();
}

async fn load(pool: &Pool, table: &str) {
    sqlx::query(&format!("SELECT * FROM {}", table)).fetch_all(pool).await.unwrap();
}
