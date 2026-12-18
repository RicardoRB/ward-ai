import java.util.ArrayList;
import java.util.List;

class BadInstanceofPassing {
  boolean wider(Object o) {
    return o instanceof String;
  }

  boolean interfaceToClass(CharSequence c) {
    return c instanceof String;
  }

  boolean listToArray(List<String> items) {
    return items instanceof ArrayList;
  }

  boolean notNull(String s) {
    return s != null;
  }

  <T> boolean variable(T value) {
    return value instanceof String;
  }

  boolean unrelatedInterface(Runnable r) {
    return r instanceof Comparable;
  }
}
