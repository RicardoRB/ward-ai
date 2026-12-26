import Foundation
import SQLite3

func concatenated(_ name: String, db: OpaquePointer?) {
  var statement: OpaquePointer?
  let sql = "SELECT * FROM users WHERE name = '" + name + "'"
  sqlite3_prepare_v2(db, sql, -1, &statement, nil)
}

func interpolated(_ city: String, db: OpaquePointer?) {
  var statement: OpaquePointer?
  sqlite3_prepare_v2(db, "SELECT id FROM places WHERE city = '\(city)'", -1, &statement, nil)
}

func twoSteps(_ column: String, db: OpaquePointer?) {
  let order = " ORDER BY " + column
  let sql = "SELECT * FROM users" + order
  sqlite3_exec(db, sql, nil, nil, nil)
}

func search(_ term: String, database: FMDatabase) throws {
  _ = try database.executeQuery("SELECT * FROM notes WHERE body LIKE '%" + term + "%'", values: nil)
}

func grdbExecute(_ name: String, db: Database) throws {
  try db.execute(sql: "DELETE FROM users WHERE name = '" + name + "'")
}

func grdbRequest(_ name: String) {
  let request: SQLRequest<Row> = SQLRequest(sql: "SELECT * FROM users WHERE name = '\(name)'")
  _ = request
}

func grdbFetch(_ name: String, db: Database) throws {
  _ = try Row.fetchAll(db, sql: "SELECT * FROM users WHERE name = '" + name + "'")
}

func liteExecute(_ table: String, db: Connection) throws {
  try db.execute("DROP TABLE " + table)
}

func liteRun(_ name: String, db: Connection) throws {
  try db.run("DELETE FROM users WHERE name = '\(name)'")
}

func litePrepare(_ name: String, db: Connection) throws {
  _ = try db.prepare("SELECT * FROM users WHERE name = '\(name)'")
}

func liteScalar(_ name: String, db: Connection) throws {
  _ = try db.scalar("SELECT count(*) FROM users WHERE name = '\(name)'")
}

func use_prepare(_ name: String, db: OpaquePointer?) {
  var statement: OpaquePointer?
  sqlite3_prepare(db, "SELECT * FROM users WHERE name = '" + name + "'", -1, &statement, nil)
}

func use_prepare_v3(_ name: String, db: OpaquePointer?) {
  var statement: OpaquePointer?
  sqlite3_prepare_v3(db, "SELECT * FROM users WHERE name = '" + name + "'", -1, &statement, nil)
}

func use_prepare16(_ name: String, db: OpaquePointer?) {
  var statement: OpaquePointer?
  sqlite3_prepare16(db, "SELECT * FROM users WHERE name = '" + name + "'", -1, &statement, nil)
}

func use_prepare16_v2(_ name: String, db: OpaquePointer?) {
  var statement: OpaquePointer?
  sqlite3_prepare16_v2(db, "SELECT * FROM users WHERE name = '" + name + "'", -1, &statement, nil)
}

func use_prepare16_v3(_ name: String, db: OpaquePointer?) {
  var statement: OpaquePointer?
  sqlite3_prepare16_v3(db, "SELECT * FROM users WHERE name = '" + name + "'", -1, &statement, nil)
}

func fmdbUpdate(_ name: String, database: FMDatabase) throws {
  _ = try database.executeUpdate("DELETE FROM users WHERE name = '" + name + "'", values: nil)
}

func fmdbStatements(_ name: String, database: FMDatabase) throws {
  _ = database.executeStatements("DELETE FROM users WHERE name = '" + name + "'")
}

func grdbFetchOne(_ name: String, db: Database) throws {
  _ = try Row.fetchOne(db, sql: "SELECT * FROM users WHERE name = '" + name + "'")
}

func grdbTyped(_ name: String) {
  let request = SQLRequest<Row>(sql: "SELECT * FROM users WHERE name = '" + name + "'")
  _ = request
}

func grdbTypedText(_ city: String) -> SQLRequest<[String: Int]> {
  SQLRequest<[String: Int]>(sql: "SELECT id FROM places WHERE city = '\(city)'")
}
