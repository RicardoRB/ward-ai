import javax.servlet.http.HttpServletRequest;
import org.apache.velocity.app.VelocityEngine;
import org.thymeleaf.TemplateEngine;
import org.thymeleaf.context.Context;

class Pages {
  void thymeleaf(HttpServletRequest request, TemplateEngine engine, Context context) {
    engine.process(request.getParameter("page"), context);
  }

  void velocity(HttpServletRequest request, VelocityEngine engine, Object context, java.io.Writer out) {
    String text = request.getParameter("body");
    engine.evaluate(context, out, "page", "Hello " + text);
  }
}
