package demo;

import java.math.BigDecimal;

final class Prices {
  // new BigDecimal(0.1) keeps the error of the double
  static final String TEXT = "new BigDecimal(0.1)";

  BigDecimal tenth() {
    return new BigDecimal("0.1");
  }

  BigDecimal whole() {
    return new BigDecimal(1);
  }

  BigDecimal exact() {
    return BigDecimal.valueOf(0.1);
  }
}
