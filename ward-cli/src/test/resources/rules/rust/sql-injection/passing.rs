fn find(conn: &Connection) {
    let id = std::env::args().nth(1).unwrap().parse::<i64>().unwrap();
    conn.execute("SELECT * FROM users WHERE id = ?1", [id]).unwrap();
}

fn all(client: &mut Client) {
    let sql = format!("SELECT * FROM {}", "users");
    client.query(&sql, &[]).unwrap();
}

async fn search(Query(params): Query<Search>, pool: Pool) {
    sqlx::query("SELECT * FROM items WHERE name = $1")
        .bind(params.name)
        .fetch_all(&pool)
        .await
        .unwrap();
}

async fn typed(Path(id): Path<i64>, pool: Pool) {
    let sql = format!("SELECT * FROM items WHERE id = {id}");
    sqlx::query_as::<_, Item>(&sql).fetch_all(&pool).await.unwrap();
}

async fn diesel_fixed(web::Json(body): web::Json<Search>, conn: &mut PgConnection) {
    diesel::sql_query("DELETE FROM items WHERE name = $1")
        .bind::<Text, _>(body.name)
        .execute(conn)
        .unwrap();
}
