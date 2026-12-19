import javax.servlet.http.HttpServletRequest
import javax.xml.parsers.DocumentBuilder
import org.dom4j.DocumentHelper
import org.xml.sax.InputSource
import java.io.StringReader

class Orders {
    fun dom4j(request: HttpServletRequest) {
        val name = request.getParameter("name")
        DocumentHelper.parseText("<order><name>" + name + "</name></order>")
    }

    fun jaxp(request: HttpServletRequest, builder: DocumentBuilder) {
        val note = request.getParameter("note") ?: ""
        val xml = "<order><note>$note</note></order>"
        builder.parse(InputSource(StringReader(xml)))
    }
}
