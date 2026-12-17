package fixture

fun f(url: String, user: String) {
    val a = PasswordAuthentication(user, "changeme".toCharArray())
    val b = PBEKeySpec("changeme".toCharArray())
    val c = DriverManager.getConnection(url, user, "changeme")
}
