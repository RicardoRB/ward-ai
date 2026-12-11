package fixture

fun f() {
    val a = MessageDigest.getInstance("MD5")
    val b = MessageDigest.getInstance("sha-1")
    val c = java.security.MessageDigest.getInstance("SHA1")
    val d = DigestUtils.md5Hex(data)
}
