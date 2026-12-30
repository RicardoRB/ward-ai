class Sample {
  static java.text.DateFormat FMT;
  String run(java.util.Date d) {
    return FMT.format(d);
  }
}

class Shared {
  static final java.util.Map<String, java.text.DateFormat> BY_NAME = new java.util.HashMap<>();

  String run(java.util.Date d) {
    return BY_NAME.get("day").format(d);
  }
}
