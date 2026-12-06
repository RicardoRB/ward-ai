package app.model

open class Account(val name: String, var balance: Int) {
    fun isActive(): Boolean = balance > 0
}
