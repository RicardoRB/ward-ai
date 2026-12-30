import javax.servlet.http.HttpServletRequest
import org.springframework.web.bind.annotation.RequestParam
import com.acme.guards.require

class Subject {
  fun direct(request: HttpServletRequest) {
    Runtime.getRuntime().exec(request.getParameter("x"))
  }

  fun propagated(request: HttpServletRequest) {
    val value = request?.getParameter("x") ?: ""
    val text = "<$value>"
    Runtime.getRuntime().exec(text)
  }

  fun annotated(@RequestParam value: String) {
    Runtime.getRuntime().exec("[${value.trim()}]")
  }

  fun crossMethod(request: HttpServletRequest) {
    val value = read(request)
    Runtime.getRuntime().exec(value)
  }

  fun read(request: HttpServletRequest): String? = request.getParameter("x")

  fun insideLet(request: HttpServletRequest) {
    request.getParameter("x")?.let { Runtime.getRuntime().exec(it) }
  }

  fun fromWhen(request: HttpServletRequest, mode: Int) {
    val value = when (mode) {
      1 -> "fixed"
      else -> request.getParameter("x")
    }
    Runtime.getRuntime().exec(value)
  }

  fun fromElvis(request: HttpServletRequest) {
    val value = request.getParameter("x") ?: "fixed"
    Runtime.getRuntime().exec(value)
  }

  fun fromProperty(request: HttpServletRequest) {
    Runtime.getRuntime().exec(request.queryString)
  }

  val started = Runtime.getRuntime().exec(readLine())

  val running: Process
    get() = Runtime.getRuntime().exec(readLine())

  fun alsoKeepsTheReceiver(request: HttpServletRequest) {
    val value = request.getParameter("x").also { Integer.parseInt(it) }
    Runtime.getRuntime().exec(value)
  }

  fun applyKeepsTheReceiver(request: HttpServletRequest) {
    val value = request.getParameter("x").apply { Integer.parseInt(this) }
    Runtime.getRuntime().exec(value)
  }

  fun insideAlso(request: HttpServletRequest) {
    request.getParameter("x").also { Runtime.getRuntime().exec("run " + it) }
  }

  fun valueOfWith(request: HttpServletRequest, prefix: String) {
    val value = with(prefix) { request.getParameter("x") }
    Runtime.getRuntime().exec(value)
  }

  fun runKeepsThis(request: HttpServletRequest) {
    request.getParameter("x").run { Runtime.getRuntime().exec(this) }
  }

  fun applyKeepsThis(request: HttpServletRequest) {
    request.getParameter("x").apply { Runtime.getRuntime().exec(this) }
  }

  fun withKeepsThisForImplicitCalls(request: HttpServletRequest) {
    with(request.getParameter("x")) { Runtime.getRuntime().exec(trim()) }
  }
}

class ImportedRequire {
  fun run(request: HttpServletRequest) {
    val n = request.getParameter("n")
    require(n == "a")
    Runtime.getRuntime().exec(n)
  }
}

class NestedAssignments {
  fun assignedInLet(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    r.getParameter("b")?.let { w = it }
    Runtime.getRuntime().exec(w)
  }

  fun assignedInRun(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    run { w = r.getParameter("b") }
    Runtime.getRuntime().exec(w)
  }

  fun assignedInEach(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    listOf(r.getParameter("b")).forEach { w = it }
    Runtime.getRuntime().exec(w)
  }

  fun assignedInPlus(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    listOf(r.getParameter("b")).forEach { w += it }
    Runtime.getRuntime().exec(w)
  }

  fun assignedInLock(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    synchronized(r) { w = r.getParameter("b") }
    Runtime.getRuntime().exec(w)
  }

  fun assignedInLocal(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    fun take() { w = r.getParameter("b") }
    take()
    Runtime.getRuntime().exec(w)
  }

  fun assignedInStored(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    val take = { w = r.getParameter("b") }
    take()
    Runtime.getRuntime().exec(w)
  }

  fun assignedInThread(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    val task = object : Runnable {
      override fun run() { w = r.getParameter("b") }
    }
    task.run()
    Runtime.getRuntime().exec(w)
  }

  fun finallyAfterRequire(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      require(w == "a")
      println()
    } finally {
      Runtime.getRuntime().exec(w)
    }
  }

  fun finallyAfterEither(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      require(w == "a" || w == "b")
      println()
    } finally {
      Runtime.getRuntime().exec(w)
    }
  }

  fun finallyAfterMessage(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      require(w == "a") { "unknown" }
      println()
    } finally {
      Runtime.getRuntime().exec(w)
    }
  }

  fun finallyAfterCheck(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      check(w == "a")
      println()
    } finally {
      Runtime.getRuntime().exec(w)
    }
  }

  fun finallyAfterLeaving(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      if (w != "a") return
    } finally {
      Runtime.getRuntime().exec(w)
    }
  }

  fun caughtAssertion(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      require(w == "a")
    } catch (e: IllegalArgumentException) {
      println()
    }
    Runtime.getRuntime().exec(w)
  }
}

class ListedInTry {
  private val ok = setOf("a", "b")

  fun finallyAfterListed(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      require(w in ok)
    } finally {
      Runtime.getRuntime().exec(w)
    }
  }
}
