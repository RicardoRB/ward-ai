import javax.servlet.http.HttpServletRequest;
import javax.xml.parsers.DocumentBuilder;
import org.dom4j.DocumentHelper;
import org.xml.sax.InputSource;
import java.io.StringReader;

class Orders {
  void dom4j(HttpServletRequest request) throws Exception {
    String name = request.getParameter("name");
    DocumentHelper.parseText("<order><name>" + name + "</name></order>");
  }

  void jaxp(HttpServletRequest request, DocumentBuilder builder) throws Exception {
    String note = request.getParameter("note");
    String xml = "<order><note>" + note + "</note></order>";
    builder.parse(new InputSource(new StringReader(xml)));
  }
}
