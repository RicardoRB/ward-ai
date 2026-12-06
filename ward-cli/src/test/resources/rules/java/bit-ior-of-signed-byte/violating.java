final class Check {
  boolean test(byte b) {
    return b | 256;
  }

  int pair(byte high, byte low) {
    return high | low;
  }

  byte negative(byte flag) {
    return (byte) (SIGN | flag);
  }
}
