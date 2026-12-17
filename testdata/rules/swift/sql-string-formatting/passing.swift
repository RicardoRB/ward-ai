func query(db: OpaquePointer?, name: String, queue: FMDatabase) {
    sqlite3_exec(db, "SELECT * FROM users", nil, nil, nil)
    sqlite3_prepare_v2(db, "SELECT * FROM users WHERE name = ?", -1, &statement, nil)
    queue.executeQuery("SELECT * FROM users WHERE name = ?", name)
    // sqlite3_exec(db, "SELECT \(name)", nil, nil, nil)
    let note = "sqlite3_exec(db, \"SELECT \\(name)\")"
}
