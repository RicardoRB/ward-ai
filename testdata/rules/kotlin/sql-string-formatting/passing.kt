package fixture

import java.sql.Connection

fun f(connection: Connection, id: String) {
    val statement = connection.prepareStatement("select * from t where id = ?")
    statement.setString(1, id)
    connection.createStatement().executeQuery("select * from t where id = 1")
    log.info("select * from t where id = $id")
    // connection.createStatement().executeQuery("select * from t where id = $id")
    val text = "executeQuery(\"select * from t where id = $id\")"
}
