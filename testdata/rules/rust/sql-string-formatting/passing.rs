fn find(conn: &Connection, name: &str) {
    conn.execute("DELETE FROM users WHERE name = ?1", [name]).unwrap();
    let text = format!("{}", name);
    conn.execute_batch("PRAGMA journal_mode = WAL;").unwrap();
    println!("{}", format!("SELECT {}", name));
}

// conn.execute(&format!("DELETE FROM users WHERE name = '{}'", name), []);
const NOTE: &str = "conn.execute(&format!(\"DELETE FROM users\"), [])";
