class Text {
  String a(StringBuilder buf, String foo) {
    buf.append("Hello World");
    buf.append(foo).append("x");
    return buf.toString();
  }
  String wardText62 = "sb.append(\"a\").append(\"b\")";
  // sb.append("a").append("b");
}
