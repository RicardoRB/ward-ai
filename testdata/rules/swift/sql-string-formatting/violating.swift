func query(db: OpaquePointer?, name: String, queue: FMDatabase) {
    sqlite3_exec(db, "SELECT * FROM users WHERE name = '\(name)'", nil, nil, nil)
    sqlite3_prepare_v2(db, "DELETE FROM users WHERE name = '\(name)'", -1, &statement, nil)
    queue.executeQuery("SELECT * FROM users WHERE name = '\(name)'")
}
