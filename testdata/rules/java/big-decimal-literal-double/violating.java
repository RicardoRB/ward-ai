package demo;

import java.math.BigDecimal;

final class Prices {
  BigDecimal tenth() {
    return new BigDecimal(0.1);
  }

  BigDecimal negative() {
    return new java.math.BigDecimal(-2.5);
  }
}
