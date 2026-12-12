class InReturnOk {
  int good(int a) {
    int x = a;
    return x + 1;
  }
  String wardText77 = "return x = 1;";
  // return x = 1;
}
class InReturnField {
  private static volatile String shared;
  private int counter;
  static String share(String value) {
    return shared = value;
  }
  int bump(int by) {
    return counter += by;
  }
}
