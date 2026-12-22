fn lookup(conn: &Connection, name: &str) {
    let sql = "SELECT * FROM users WHERE name = ?1";
    conn.execute(sql, [name]).unwrap();
    let label = format!("user {name}");
    println!("{label}");
}

// let sql = format!("x {name}"); conn.execute(&sql, []) in a comment
const NOTE: &str = "let sql = format!(\"x {name}\"); conn.execute(&sql, [])";

const COLUMNS: &str = "id, name";
const LIMIT: u32 = 10;

struct Users;

impl Users {
    const TABLE: &'static str = "users";

    fn page(conn: &Connection) {
        let sql = format!("SELECT {COLUMNS} FROM t LIMIT {LIMIT}");
        conn.prepare(&sql).unwrap();
        let named = format!("SELECT {} FROM {} LIMIT {limit}", schema::COLUMNS, Self::TABLE, limit = LIMIT);
        conn.execute(&named, []).unwrap();
    }
}
