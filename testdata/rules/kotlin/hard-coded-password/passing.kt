package fixture

fun f(url: String, user: String, password: String, chars: CharArray) {
    val a = PasswordAuthentication(user, password.toCharArray())
    val b = PBEKeySpec(chars)
    val c = DriverManager.getConnection(url, user, System.getenv("DB_PASSWORD"))
    val d = PBEKeySpec("".toCharArray())
    val e = DriverManager.getConnection(url)
    // val x = PBEKeySpec("changeme".toCharArray())
    val text = "PBEKeySpec(\"changeme\".toCharArray())"
}
