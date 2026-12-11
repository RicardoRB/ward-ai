package demo;

import java.net.URI;

final class Links {
  // first.equals(second) on URL resolves the host
  static final String TEXT = "first.equals(second)";

  boolean same(URI first, URI second) {
    return first.equals(second);
  }

  int code(URI first) {
    return first.hashCode();
  }
}
