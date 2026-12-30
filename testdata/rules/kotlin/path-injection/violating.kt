import java.io.File
import javax.servlet.http.HttpServletRequest
import org.springframework.web.bind.annotation.RequestParam

class Subject {
  fun direct(request: HttpServletRequest) {
    File(request.getParameter("x"))
  }

  fun propagated(request: HttpServletRequest) {
    val value = request?.getParameter("x") ?: ""
    val text = "<$value>"
    File(text)
  }

  fun annotated(@RequestParam value: String) {
    File("[${value.trim()}]")
  }

  fun crossMethod(request: HttpServletRequest) {
    val value = read(request)
    File(value)
  }

  fun read(request: HttpServletRequest): String? = request.getParameter("x")
}

class FileController(private val files: FileService) {
  fun show(@RequestParam name: String) {
    files.open(name)
  }

  fun shown() {
    call.parameters["n"]?.openFile()
  }
}

class FileService {
  fun open(wanted: String) {
    File("/data/$wanted")
  }
}

fun String.openFile() = File(this)

class Properties(private val key: String) {
  // A key that is not constant, or a property the deployment defines, is not trusted.
  fun byName() = File(System.getProperty(key))

  fun custom() = File(System.getProperty("app.upload.dir") + "/tmp")

  fun fromRequest(request: HttpServletRequest) =
    File(System.getProperty("java.home"), request.getParameter("name"))
}

class NotEqualToLiteral {
  fun either(request: HttpServletRequest) {
    val n = request.getParameter("n")
    if (n == "a" || request.isSecure) {
      File("/data/either" + n)
    }
  }

  fun afterwards(request: HttpServletRequest) {
    val n = request.getParameter("n")
    if (n == "a") {
      File("/data/fixed")
    }
    File("/data/after" + n)
  }

  fun notEqual(request: HttpServletRequest) {
    val n = request.getParameter("n")
    if (n != "a") {
      File("/data/other" + n)
    }
  }

  fun template(request: HttpServletRequest) {
    val n = request.getParameter("n")
    if (n == "a${request.method}") {
      File("/data/template" + n)
    }
  }

  fun variable(request: HttpServletRequest) {
    val n = request.getParameter("n")
    if (n == request.method) {
      File("/data/variable" + n)
    }
  }

  fun noExit(request: HttpServletRequest) {
    val n = request.getParameter("n")
    if (n != "a") println()
    File("/data/noexit" + n)
  }

  fun oneLoose(request: HttpServletRequest) {
    val n = request.getParameter("n")
    require(n == "a" || n.isEmpty())
    File("/data/loose" + n)
  }

  fun mixed(request: HttpServletRequest) {
    val n = request.getParameter("n")
    when (n) {
      "a", request.method -> File("/data/mixed" + n)
    }
  }

  fun ranged(request: HttpServletRequest) {
    val n = request.getParameter("n")
    when (n) {
      !in listOf("a") -> File("/data/ranged" + n)
    }
  }

  fun declared(request: HttpServletRequest) {
    val n = request.getParameter("n")
    when (val m = n) {
      "a" -> File("/data/declared" + m)
      n == "b" -> File("/data/subject" + n)
    }
  }

  fun replaced(request: HttpServletRequest) {
    val n = request.getParameter("n")
    var m = n
    if (m == "a") {
      m = request.getParameter("m")
      File("/data/replaced" + m)
    }
  }
}

class OwnAssert {
  fun require(condition: Boolean) {}

  fun open(request: HttpServletRequest) {
    val n = request.getParameter("n")
    require(n == "a")
    File("/data/own" + n)
  }
}

class NestedAssignments {
  fun assignedInLet(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    r.getParameter("b")?.let { w = it }
    File("/data/" + w).delete()
  }

  fun assignedInRun(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    run { w = r.getParameter("b") }
    File("/data/" + w).delete()
  }

  fun assignedInEach(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    listOf(r.getParameter("b")).forEach { w = it }
    File("/data/" + w).delete()
  }

  fun assignedInPlus(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    listOf(r.getParameter("b")).forEach { w += it }
    File("/data/" + w).delete()
  }

  fun assignedInLock(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    synchronized(r) { w = r.getParameter("b") }
    File("/data/" + w).delete()
  }

  fun assignedInLocal(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    fun take() { w = r.getParameter("b") }
    take()
    File("/data/" + w).delete()
  }

  fun assignedInStored(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    val take = { w = r.getParameter("b") }
    take()
    File("/data/" + w).delete()
  }

  fun assignedInThread(r: HttpServletRequest) {
    var w = r.getParameter("a")
    if (w != "a") return
    val task = object : Runnable {
      override fun run() { w = r.getParameter("b") }
    }
    task.run()
    File("/data/" + w).delete()
  }

  fun finallyAfterRequire(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      require(w == "a")
      println()
    } finally {
      File("/data/" + w).delete()
    }
  }

  fun finallyAfterEither(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      require(w == "a" || w == "b")
      println()
    } finally {
      File("/data/" + w).delete()
    }
  }

  fun finallyAfterMessage(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      require(w == "a") { "unknown" }
      println()
    } finally {
      File("/data/" + w).delete()
    }
  }

  fun finallyAfterCheck(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      check(w == "a")
      println()
    } finally {
      File("/data/" + w).delete()
    }
  }

  fun finallyAfterLeaving(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      if (w != "a") return
    } finally {
      File("/data/" + w).delete()
    }
  }

  fun caughtAssertion(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      require(w == "a")
    } catch (e: IllegalArgumentException) {
      println()
    }
    File("/data/" + w).delete()
  }
}

class ListedInTry {
  private val ok = setOf("a", "b")

  fun finallyAfterListed(r: HttpServletRequest) {
    val w = r.getParameter("a")
    try {
      require(w in ok)
    } finally {
      File("/data/" + w).delete()
    }
  }
}
