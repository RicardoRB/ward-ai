package fixture

fun f(password: String) {
    val a = UsernamePasswordCredentials("admin", password)
    val b = Credentials.basic("admin", System.getenv("DB_PASSWORD"))
    val c = Credentials.basic("admin", "$password")
    val url = "jdbc:postgresql://db/app?user=app&password=$password"
    val query = "select * from users where password=?"
    // val d = Credentials.basic("admin", "s3cretValue")
}
