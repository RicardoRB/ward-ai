import java.io.PrintWriter
import javax.servlet.http.HttpServletRequest
import org.springframework.web.bind.annotation.RequestParam

class Subject {
  fun constant(request: HttpServletRequest, out: PrintWriter) {
    val unused = request.getParameter("x")
    out.println("fixed")
  }

  fun overwritten(request: HttpServletRequest, out: PrintWriter) {
    var value = request.getParameter("x")
    value = "fixed"
    out.println(value)
  }
}

class EqualToLiteral {
  fun branch(request: HttpServletRequest, db: PrintWriter) {
    val n = request.getParameter("n")
    if ("a".equals(n) || n == "b") {
      db.println(n)
    }
  }

  fun leaves(request: HttpServletRequest, db: PrintWriter) {
    val n = request.getParameter("n")
    check(n == "a")
    db.println(n)
  }
}
