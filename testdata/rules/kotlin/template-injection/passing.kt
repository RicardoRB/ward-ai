import javax.servlet.http.HttpServletRequest
import org.apache.velocity.app.VelocityEngine
import org.thymeleaf.TemplateEngine
import org.thymeleaf.context.Context

class Pages {
    fun fixed(request: HttpServletRequest, engine: TemplateEngine, context: Context) {
        context.setVariable("page", request.getParameter("page"))
        engine.process("page", context)
    }

    fun overwritten(request: HttpServletRequest, engine: VelocityEngine, context: Any, out: Any) {
        var text = request.getParameter("body") ?: ""
        text = "fixed"
        engine.evaluate(context, out, "page", text)
    }
}
