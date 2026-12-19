use axum::extract::Query;

async fn find(conn: &Connection, Query(params): Query<Find>) {
    let sql = format!("SELECT * FROM users WHERE id = {}", params.id);
    conn.execute(&sql, []).unwrap();
}
