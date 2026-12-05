fn find(conn: &Connection) {
    let id = std::env::args().nth(1).unwrap();
    let sql = format!("SELECT * FROM users WHERE id = {}", id);
    conn.execute(&sql, []).unwrap();
}

fn count(client: &mut Client) {
    let table = std::env::var("TABLE").unwrap();
    let text = format!("SELECT count(*) FROM {table}");
    client.query(&text, &[]).unwrap();
}

async fn search(Query(params): Query<Search>, pool: Pool) {
    let sql = format!("SELECT * FROM items WHERE name = '{}'", params.name);
    sqlx::query(&sql).fetch_all(&pool).await.unwrap();
}

async fn typed(Path(name): Path<String>, pool: Pool) {
    sqlx::query_as::<_, Item>(&format!("SELECT * FROM items WHERE name = '{name}'"))
        .fetch_all(&pool)
        .await
        .unwrap();
}

async fn diesel_raw(web::Json(body): web::Json<Search>, conn: &mut PgConnection) {
    diesel::sql_query(format!("DELETE FROM items WHERE name = '{}'", body.name))
        .execute(conn)
        .unwrap();
}

async fn raw_text(Form(form): Form<Search>, pool: Pool) {
    sqlx::raw_sql(&form.name).execute(&pool).await.unwrap();
}

#[get("/items/<name>")]
async fn rocket_item(name: &str, pool: &State<Pool>) {
    let sql = ["SELECT * FROM items WHERE name = '", name, "'"].concat();
    sqlx::query(&sql).fetch_all(&**pool).await.unwrap();
}
