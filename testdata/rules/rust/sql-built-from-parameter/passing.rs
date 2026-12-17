fn lookup(conn: &Connection, name: &str) {
    let sql = "SELECT * FROM users WHERE name = ?1";
    conn.execute(sql, [name]).unwrap();
    let label = format!("user {name}");
    println!("{label}");
}

// let sql = format!("x {name}"); conn.execute(&sql, []) in a comment
const NOTE: &str = "let sql = format!(\"x {name}\"); conn.execute(&sql, [])";
