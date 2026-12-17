class UselessOk {
  void good(boolean a) {
    if (a) {
      System.out.println();
    }
  }
}

final class QuotedJavaUcfUselessControlFlowNextLine {
  // if (a) ;
  private String quoted = "if (a) ;";
}
