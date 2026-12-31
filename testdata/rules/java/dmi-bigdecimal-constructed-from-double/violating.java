final class Money {
  java.math.BigDecimal tenth() {
    return new BigDecimal(0.1);
  }
}

final class Rounded {
  Object[] values() {
    return new Object[] {
      new BigDecimal(-0.3),
      new BigDecimal(0.1000000000000000055511151231257827)
    };
  }
}
