package app

import app.model.Account

interface Repository {
    fun find(name: String): Account?
    fun all(): List<Account>
    fun label(): String = "repo"
}
