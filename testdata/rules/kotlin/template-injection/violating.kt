import javax.servlet.http.HttpServletRequest
import org.apache.velocity.app.VelocityEngine
import org.thymeleaf.TemplateEngine
import org.thymeleaf.context.Context

class Pages {
    fun thymeleaf(request: HttpServletRequest, engine: TemplateEngine, context: Context) {
        engine.process(request.getParameter("page"), context)
    }

    fun velocity(request: HttpServletRequest, engine: VelocityEngine, context: Any, out: Any) {
        val text = request.getParameter("body") ?: ""
        engine.evaluate(context, out, "page", "Hello $text")
    }
}
