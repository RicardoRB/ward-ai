final class Check {
  boolean test(byte b) {
    return (b & 0xff) | 256;
  }
}















final class Flags {
  private static final byte FIRST = 0b0001;
  private static final byte SECOND = 0b0010;

  static byte both() {
    return (byte) (FIRST | SECOND);
  }
}
