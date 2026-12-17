class Text {
  StringBuffer sb = new StringBuffer("x");
}

final class QuotedJavaStringBufferInstantiationWithChar {
  // StringBuffer sb = new StringBuffer('x');
  private String quoted = "StringBuffer sb = new StringBuffer('x');";
}
