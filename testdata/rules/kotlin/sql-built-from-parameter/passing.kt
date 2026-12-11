package fixture

import java.sql.Connection

fun f(connection: Connection, id: String) {
    connection.createStatement().executeQuery("select * from t " + "where id = 1")
    connection.prepareStatement("select * from t where id = ?").setString(1, id)
    val message = "select * from t where id = " + id
    // connection.createStatement().executeQuery("select * from t where id = " + id)
    val text = "executeQuery(\"select\" + id)"
}
