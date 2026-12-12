package demo;

import java.net.URL;

final class Links {
  boolean same(URL first, URL second) {
    return first.equals(second);
  }

  int code(URL first) {
    return first.hashCode();
  }
}
