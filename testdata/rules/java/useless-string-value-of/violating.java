class Values {
  String a(int i) {
    String s = "a" + String.valueOf(i);
    return s;
  }
}

class Numbers {
  char[] chars;

  String all(int count, Object value) {
    return "a" + String.valueOf(count)
        + String.valueOf(value);
  }
}
