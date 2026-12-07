package app

import app.model.Account
import app.model.Status

class Service(private val repo: Repository, val accounts: List<Account>) : Base() {
    fun owner(): String {
        val account: Account = repo.find("id")
        val name = account.name
        val upper = account.getName().uppercase()
        val total = repo.count() + 1
        val fresh = Account("x", 2)
        val status = Status.OPEN
        val label = Repository.label(total)
        val first = repo.all().get(0)
        return name + label + first.balance
    }

    fun inherited(): Int = size() + limit

    fun loop() {
        for (account in repo.all()) {
            account.deposit(1)
        }
    }
}

class Wrapped(account: Account) : Account("w", 0) {
    val copy: Account = account
    fun same() = copy.isActive
}
