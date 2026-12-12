package fixture

fun f() {
    val a = UsernamePasswordCredentials("admin", "s3cretValue")
    val b = Credentials.basic("admin", "s3cretValue")
    val url = "jdbc:postgresql://db/app?user=app&password=s3cretValue"
}
