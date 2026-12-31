import Foundation
import SQLite3

func find(_ url: URL, db: OpaquePointer?) {
  let name = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
  var statement: OpaquePointer?
  let sql = "SELECT * FROM users WHERE name = '" + name + "'"
  sqlite3_prepare_v2(db, sql, -1, &statement, nil)
}

func findInterpolated(_ req: Request, db: OpaquePointer?) {
  let city = req.query.get("city") ?? ""
  var statement: OpaquePointer?
  sqlite3_prepare_v2(db, "SELECT id FROM places WHERE city = '\(city)'", -1, &statement, nil)
}

func removeOld(_ url: URL, db: OpaquePointer?) {
  let table = url.query ?? ""
  sqlite3_exec(db, "DELETE FROM " + table, nil, nil, nil)
}

func search(_ url: URL, database: FMDatabase) throws {
  let term = URLComponents(url: url, resolvingAgainstBaseURL: false)?.query ?? ""
  _ = try database.executeQuery("SELECT * FROM notes WHERE body LIKE '%" + term + "%'", values: nil)
}

func wordsNameTables(_ url: URL, database: FMDatabase) throws {
  let table = url.query ?? ""
  guard table.allSatisfy({ $0.isASCII && $0.isLetter }) else { return }
  _ = try database.executeQuery("SELECT * FROM " + table, values: nil)
}

func eitherOrTheQuery(_ url: URL, database: FMDatabase) throws {
  let table = url.query == "a" ? "users" : url.query!
  _ = try database.executeQuery("SELECT * FROM " + table, values: nil)
}

func appendedOrder(_ url: URL, database: FMDatabase, flag: Bool) throws {
  var query = "SELECT * FROM " + (url.query ?? "")
  query += flag ? " ASC" : " DESC"
  _ = try database.executeQuery(query, values: nil)
}
