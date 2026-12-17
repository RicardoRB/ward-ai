import org.w3c.dom.Document;

class Dom {
  int visit(Document doc) {
    int seen = 0;
    for (int i = 0; i < doc.getElementsByTagName("item").getLength(); i++) {
      seen++;
    }
    while (seen < doc.getElementsByTagNameNS("*", "item").getLength()) {
      seen++;
    }
    return seen;
  }
}
