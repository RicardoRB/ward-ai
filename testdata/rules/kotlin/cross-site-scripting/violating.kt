import java.io.PrintWriter
import javax.servlet.http.HttpServletRequest
import org.springframework.web.bind.annotation.RequestParam

class Subject {
  fun direct(request: HttpServletRequest, out: PrintWriter) {
    out.println(request.getParameter("x"))
  }

  fun propagated(request: HttpServletRequest, out: PrintWriter) {
    val value = request?.getParameter("x") ?: ""
    val text = "<$value>"
    out.println(text)
  }

  fun annotated(@RequestParam value: String, out: PrintWriter) {
    out.println("[${value.trim()}]")
  }

  fun crossMethod(request: HttpServletRequest, out: PrintWriter) {
    val value = read(request)
    out.println(value)
  }

  fun read(request: HttpServletRequest): String? = request.getParameter("x")
}

class NotEqualToLiteral {
  fun either(request: HttpServletRequest, db: PrintWriter) {
    val n = request.getParameter("n")
    if (n == "a" || request.isSecure) {
      db.println(n)
    }
  }
}

class CheckedLiteral {
  fun leaves(request: HttpServletRequest, db: PrintWriter) {
    val n = request.getParameter("n")
    check(n == "a")
    db.println(n)
  }
}
