import Foundation
import SQLite3

func bound(_ name: String, db: OpaquePointer?) {
  var statement: OpaquePointer?
  sqlite3_prepare_v2(db, "SELECT * FROM users WHERE name = ?", -1, &statement, nil)
  sqlite3_bind_text(statement, 1, name, -1, nil)
}

func numeric(_ raw: String, db: OpaquePointer?) {
  let id = Int(raw) ?? 0
  var statement: OpaquePointer?
  sqlite3_prepare_v2(db, "SELECT * FROM users WHERE id = \(id)", -1, &statement, nil)
}

func literal(db: OpaquePointer?) {
  var statement: OpaquePointer?
  let sql = "SELECT * FROM users"
  sqlite3_prepare_v2(db, sql, -1, &statement, nil)
}

func searchBound(_ term: String, database: FMDatabase) throws {
  _ = try database.executeQuery("SELECT * FROM notes WHERE body LIKE ?", values: [term])
}

func unrelated(_ name: String) -> String {
  let message = "no user called " + name
  return message
}

func grdbBound(_ name: String, db: Database) throws {
  try db.execute(sql: "DELETE FROM users WHERE name = ?", arguments: [name])
}

func grdbFetchBound(_ name: String, db: Database) throws {
  _ = try Row.fetchAll(db, sql: "SELECT * FROM users WHERE name = ?", arguments: [name])
}

func liteBound(_ name: String, db: Connection) throws {
  try db.run("DELETE FROM users WHERE name = ?", name)
  _ = try db.scalar("SELECT count(*) FROM users WHERE name = ?", name)
  _ = try db.prepare("SELECT * FROM users WHERE name = ?", name)
}

func grdbTypedBound(_ name: String) -> SQLRequest<Row> {
  SQLRequest<Row>(sql: "SELECT * FROM users WHERE name = ?", arguments: [name])
}

func typedText(_ name: String) -> Message<Row> {
  Message<Row>(sql: "no user called " + name)
}
