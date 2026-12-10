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
