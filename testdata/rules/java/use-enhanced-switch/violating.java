class Sample {
  String name(int code) {
    String result;
    switch (code) {
      case 1:
        result = "one";
        break;
      case 2:
      case 3:
        result = "few";
        break;
      default:
        result = "many";
    }
    return result;
  }
}
