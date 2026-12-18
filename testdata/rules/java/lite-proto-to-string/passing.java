class LiteTextPassing {
  String text(LiteProto proto, FullProto full, String note) {
    String a = full.toString();
    String b = "proto: " + full;
    String c = note + proto.getId();
    String d = String.valueOf(proto.getId());
    return a + b + c + d;
  }
}
