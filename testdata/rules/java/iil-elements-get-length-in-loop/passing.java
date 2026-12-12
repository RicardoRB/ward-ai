import org.w3c.dom.Document;
import org.w3c.dom.NodeList;

class Dom {
  int visit(Document doc) {
    NodeList items = doc.getElementsByTagName("item");
    int seen = 0;
    for (int i = 0, n = items.getLength(); i < n; i++) {
      seen++;
    }
    int once = doc.getElementsByTagName("item").getLength();
    for (int i = 0; i < doc.getChildNodes().getLength(); i++) {
      seen++;
    }
    // for (;;) { doc.getElementsByTagName("item").getLength(); } in a comment
    String text = "doc.getElementsByTagName(\"item\").getLength()";
    return seen + once;
  }
}
