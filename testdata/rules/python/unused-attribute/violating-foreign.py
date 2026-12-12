def open_store(g, sqlite3):
    g.db = sqlite3.connect("store.db")
    g.db.row_factory = sqlite3.Row
    return g.db
