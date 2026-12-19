import javax.servlet.http.HttpServletRequest
import javax.xml.parsers.DocumentBuilder
import org.apache.commons.text.StringEscapeUtils
import org.dom4j.DocumentHelper
import org.xml.sax.InputSource
import java.io.StringReader

class Orders {
    fun escaped(request: HttpServletRequest) {
        val name = StringEscapeUtils.escapeXml10(request.getParameter("name"))
        DocumentHelper.parseText("<order><name>" + name + "</name></order>")
    }

    fun fixed(builder: DocumentBuilder) {
        builder.parse(InputSource(StringReader("<order><note>none</note></order>")))
    }

    fun number(request: HttpServletRequest) {
        val count = Integer.parseInt(request.getParameter("count"))
        DocumentHelper.parseText("<order><count>$count</count></order>")
    }
}
