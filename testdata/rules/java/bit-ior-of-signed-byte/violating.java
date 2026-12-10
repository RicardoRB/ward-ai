final class Check { static final byte SIGN = (byte) 0x80;
  boolean test(byte b) {
    return b | 256;
  }

  int pair(byte high, byte low) {
    return high | low;
  }

  int negative(byte flag) {
    return SIGN | flag;
  }

  int shifted(byte[] b, int i) {
    return (b[i] << 8) | b[i + 1];
  }
}
