import java.util.Enumeration;
import java.util.Iterator;

final class Legacy {
  void visit(Iterator<String> names, Enumeration<String> roots) {
    while (roots.hasMoreElements()) {
      roots.nextElement();
    }
  }
}

final class QuotedJavaReplaceEnumerationWithIterator {
  // final class Legacy implements Enumeration<String> {
  private String quoted = "final class Legacy implements Enumeration<String> {";
}
