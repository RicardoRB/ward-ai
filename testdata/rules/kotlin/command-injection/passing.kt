import javax.servlet.http.HttpServletRequest
import org.springframework.web.bind.annotation.RequestParam

class Subject {
  fun constant(request: HttpServletRequest) {
    val unused = request.getParameter("x")
    Runtime.getRuntime().exec("fixed")
  }

  fun overwritten(request: HttpServletRequest) {
    var value = request.getParameter("x")
    value = "fixed"
    Runtime.getRuntime().exec(value)
  }

  fun sanitizedInLet(request: HttpServletRequest) {
    val port = request.getParameter("x").let { Integer.parseInt(it) }
    Runtime.getRuntime().exec("run " + port)
  }

  fun branchInsideLet(request: HttpServletRequest) {
    request.getParameter("x")?.let {
      var value = it
      if (value.isEmpty()) {
        value = "fixed"
        Runtime.getRuntime().exec(value)
      }
    }
  }

  fun sanitizedBranch(request: HttpServletRequest) {
    val port = if (request.getParameter("x") == null) "80" else Integer.parseInt(request.getParameter("x")).toString()
    Runtime.getRuntime().exec("run " + port)
  }

  fun sanitizedLetWithDefault(request: HttpServletRequest) {
    val port = request.getParameter("x")?.let { Integer.parseInt(it) } ?: 80
    Runtime.getRuntime().exec("run " + port)
  }

  fun leavesWhenMissing(request: HttpServletRequest) {
    val value = request.getParameter("x") ?: return
    Runtime.getRuntime().exec("fixed")
  }

  val fixedProperty = Runtime.getRuntime().exec("fixed")

  fun readsAProperty(request: HttpServletRequest) {
    val unused = request.queryString
    Runtime.getRuntime().exec("fixed")
  }

  fun sanitizedInRun(request: HttpServletRequest) {
    val port = request.getParameter("x").run { Integer.parseInt(this) }
    Runtime.getRuntime().exec("run " + port)
  }

  fun sanitizedInWith(request: HttpServletRequest) {
    val port = with(request.getParameter("x")) { Integer.parseInt(this) }
    Runtime.getRuntime().exec("run " + port)
  }

  fun sanitizedInsideAlso(request: HttpServletRequest) {
    request.getParameter("x").also { Runtime.getRuntime().exec("run " + Integer.parseInt(it)) }
  }

  fun sanitizedInsideLet(request: HttpServletRequest) {
    request.getParameter("x").let {
      val port = Integer.parseInt(it)
      Runtime.getRuntime().exec("run " + port)
    }
  }

  fun sanitizedThis(request: HttpServletRequest) {
    request.getParameter("x").run { Runtime.getRuntime().exec(Integer.parseInt(this).toString()) }
  }

  fun fixedReceiverIsClean() {
    "fixed".run { Runtime.getRuntime().exec(this) }
    with("fixed") { Runtime.getRuntime().exec(trim()) }
  }
}

class ListedInTry {
  private val ok = setOf("a", "b")

  fun requiredThenUsed(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      require(w in ok)
      Runtime.getRuntime().exec(w)
    } catch (e: IllegalArgumentException) {
      println()
    }
  }
}
