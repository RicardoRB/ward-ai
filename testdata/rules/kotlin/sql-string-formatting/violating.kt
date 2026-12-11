package fixture

import java.sql.Connection

fun f(connection: Connection, id: String, table: String) {
    connection.createStatement().executeQuery("select * from t where id = $id")
    connection.createStatement().executeUpdate("delete from ${table} where id = 1")
    connection.prepareStatement("select * from t where id = %s".format(id))
    connection.prepareStatement(String.format("select * from t where id = %s", id))
}
