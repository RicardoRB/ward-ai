package demo;

import java.math.BigDecimal;

final class Prices {
  // a.equals(b) compares the scale too
  static final String TEXT = "a.equals(b)";

  boolean same(BigDecimal a, BigDecimal b) {
    return a.compareTo(b) == 0;
  }

  boolean name(String a, String b) {
    return a.equals(b);
  }
}
