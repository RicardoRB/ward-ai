package fixture

fun check(flag: Boolean, other: Boolean) {
    if (flag == true) run()
    if (other && true) run()
    if (!false) run()
}
