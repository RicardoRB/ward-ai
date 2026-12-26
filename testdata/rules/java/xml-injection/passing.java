import javax.servlet.http.HttpServletRequest;
import javax.xml.parsers.DocumentBuilder;
import org.apache.commons.text.StringEscapeUtils;
import org.dom4j.DocumentHelper;
import org.xml.sax.InputSource;
import java.io.StringReader;

class Orders {
  void escaped(HttpServletRequest request) throws Exception {
    String name = StringEscapeUtils.escapeXml10(request.getParameter("name"));
    DocumentHelper.parseText("<order><name>" + name + "</name></order>");
  }

  void fixed(DocumentBuilder builder) throws Exception {
    builder.parse(new InputSource(new StringReader("<order><note>none</note></order>")));
  }

  void number(HttpServletRequest request) throws Exception {
    int count = Integer.parseInt(request.getParameter("count"));
    DocumentHelper.parseText("<order><count>" + count + "</count></order>");
  }
}
