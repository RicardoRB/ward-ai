final class Check { static final byte SIGN = (byte) 0x80;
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
