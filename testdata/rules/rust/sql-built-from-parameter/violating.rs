fn lookup(conn: &Connection, name: &str) {
    let sql = format!("SELECT * FROM users WHERE name = '{name}'");
    conn.execute(&sql, []).unwrap();
}
fn fetch(pool: &Pool, name: &str) {
    let mut text = format!("SELECT * FROM users WHERE name = '{name}'");
    let rows = sqlx::query(&text);
}
