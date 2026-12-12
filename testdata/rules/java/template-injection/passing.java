import javax.servlet.http.HttpServletRequest;
import org.apache.velocity.app.VelocityEngine;
import org.thymeleaf.TemplateEngine;
import org.thymeleaf.context.Context;

class Pages {
  void fixed(HttpServletRequest request, TemplateEngine engine, Context context) {
    context.setVariable("name", request.getParameter("name"));
    engine.process("welcome", context);
  }

  void velocity(HttpServletRequest request, VelocityEngine engine, Object context, java.io.Writer out) {
    String text = request.getParameter("body");
    engine.evaluate(context, out, "page", "Hello fixed text");
  }

  // engine.process(request.getParameter("page"), context)
  String quoted = "engine.process(request.getParameter(\"page\"), context)";
}
