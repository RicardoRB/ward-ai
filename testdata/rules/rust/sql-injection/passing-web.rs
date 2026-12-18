use axum::extract::Path;

async fn find(conn: &Connection, Path(id): Path<i64>) {
    let sql = format!("SELECT * FROM users WHERE id = {}", id);
    conn.execute(&sql, []).unwrap();
}
