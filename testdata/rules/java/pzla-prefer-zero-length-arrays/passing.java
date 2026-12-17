final class Check {
  int[] none(boolean flag) {
    if (flag) {
      return new int[0];
    }
    return new int[1];
  }
}

final class QuotedJavaPzlaPreferZeroLengthArrays {
  // int[] none(boolean flag) {
  private String quoted = "int[] none(boolean flag) {";
}
