class LiteText {
  String text(LiteProto proto) {
    String a = "proto: " + proto;
    String b = proto.toString();
    return a + b;
  }
}
