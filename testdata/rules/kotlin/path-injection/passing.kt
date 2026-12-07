import java.io.File
import javax.servlet.http.HttpServletRequest
import org.springframework.web.bind.annotation.RequestParam

class Subject {
  fun constant(request: HttpServletRequest) {
    val unused = request.getParameter("x")
    File("fixed")
  }

  fun overwritten(request: HttpServletRequest) {
    var value = request.getParameter("x")
    value = "fixed"
    File(value)
  }
}

class SafeFileController(private val files: SafeFileService) {
  fun show(@RequestParam name: String) {
    files.open(name)
  }

  fun shown() {
    "fixed".openFile()
  }
}

class SafeFileService {
  fun open(wanted: String) {
    File("/data/fixed")
  }
}

fun String.openFile() = File(this)

class Runtimes {
  // The JVM sets these properties from the operating system, not from a request.
  fun library() = File(System.getProperty("java.home"), "lib")

  fun home() = File(System.getProperty("user.home") + "/.app/tmp")

  fun local(): File {
    val location = System.getProperty("java.io.tmpdir") + "/app"
    return File(location)
  }

  fun withDefault() = File(System.getProperty("user.dir", "."), "data")
}
