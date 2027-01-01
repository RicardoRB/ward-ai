fn find(conn: &Connection) {
    let id = std::env::args().nth(1).unwrap().parse::<i64>().unwrap();
    conn.execute("SELECT * FROM users WHERE id = ?1", [id]).unwrap();
}

fn all(client: &mut Client) {
    let sql = format!("SELECT * FROM {}", "users");
    client.query(&sql, &[]).unwrap();
}

// a method of a type of the project is that method, whatever a library calls by the same name
struct Interpreter;

impl Interpreter {
    fn query(path: &str) -> usize {
        path.len()
    }
}

fn interpret() {
    let path = std::env::args().nth(1).unwrap();
    Interpreter::query(&path);
}
