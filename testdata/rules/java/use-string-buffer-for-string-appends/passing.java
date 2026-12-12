class Concat {
  String a() {
    String result = "";
    result += "x";
    return result;
  }
}

final class QuotedJavaUseStringBufferForStringAppends {
  // result += "x";
  private String quoted = "result += \"x\";";
}
