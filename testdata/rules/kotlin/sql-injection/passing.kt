import java.sql.Statement
import javax.servlet.http.HttpServletRequest
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.*
import org.springframework.jdbc.core.JdbcTemplate

class Subject {
  fun constant(request: HttpServletRequest, statement: Statement) {
    val unused = request.getParameter("x")
    statement.executeQuery("fixed")
  }

  fun overwritten(request: HttpServletRequest, statement: Statement) {
    var value = request.getParameter("x")
    value = "fixed"
    statement.executeQuery(value)
  }

  fun ktor(statement: Statement) {
    val id = call.parameters["id"]
    statement.executeQuery("select 1")
  }
}

class SafeController(private val accounts: SafeAccounts) {
  @GetMapping("/accounts")
  fun listAccounts(@RequestParam name: String) {
    accounts.byName(name)
  }

  fun extensionAccounts() {
    "fixed".queryAccounts(accounts)
  }
}

class SafeAccounts(private val jdbc: JdbcTemplate) {
  fun byName(wanted: String) {
    jdbc.queryForList("select * from t where n = ?", wanted)
  }
}

fun String.queryAccounts(accounts: SafeAccounts) = accounts.byName(this)

class EqualToLiteral {
  fun branch(request: HttpServletRequest, db: Statement) {
    val n = request.getParameter("n")
    if ("a".equals(n) || n == "b") {
      db.executeQuery("select " + n)
    }
  }

  fun leaves(request: HttpServletRequest, db: Statement) {
    val n = request.getParameter("n")
    check(n == "a")
    db.executeQuery("select " + n)
  }
}

class EqualInLambda {
  fun kept(request: HttpServletRequest, db: Statement, pool: Runner) {
    val n = request.getParameter("n")
    if (n == "a") {
      pool.submit { db.executeQuery("select " + n) }
    }
    var m = request.getParameter("m")
    require(m == "b")
    pool.submit { db.executeQuery("select " + m) }
    db.executeQuery("select " + m)
  }
}

class ReassignedBeforeGuard {
  fun kept(request: HttpServletRequest, db: Statement, pool: Runner) {
    var n = request.getParameter("n")
    n = n.trim()
    require(n == "a")
    pool.submit { db.executeQuery("select " + n) }
  }
}
