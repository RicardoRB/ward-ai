fn lookup(conn: &Connection, name: &str) {
    let sql = format!("SELECT * FROM users WHERE name = '{name}'");
    conn.execute(&sql, []).unwrap();
}
fn fetch(pool: &Pool, name: &str) {
    let mut text = format!("SELECT * FROM users WHERE name = '{name}'");
    let rows = sqlx::query(&text);
}
fn filtered(conn: &Connection, name: &str) {
    let sql = format!("SELECT {COLUMNS} FROM users WHERE name = '{name}'");
    conn.execute(&sql, []).unwrap();
}
fn grown(conn: &Connection, clause: &str) {
    let mut sql = format!("SELECT {COLUMNS} FROM users");
    sql.push_str(clause);
    conn.execute(&sql, []).unwrap();
}
fn local(conn: &Connection, table: &str) {
    let limit = 5;
    let sql = format!("SELECT * FROM {} LIMIT {limit}", table);
    conn.prepare(&sql).unwrap();
}
