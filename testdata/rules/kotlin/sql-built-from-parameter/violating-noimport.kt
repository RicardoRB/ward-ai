package fixture

fun f(connection: Connection, id: String) {
    connection.createStatement().executeQuery("select * from t where id = " + id)
    connection.prepareStatement(id + " order by name")
}
