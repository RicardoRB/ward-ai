class Lengths {
  int a(StringBuilder sb) {
    return sb.length();
  }
}

final class QuotedJavaUseStringBufferLength {
  // return sb.toString().length();
  private String quoted = "return sb.toString().length();";
}
