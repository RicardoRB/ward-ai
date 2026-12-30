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

class Characters {
  private String label;
  private int count;

  void other() {
    char[] value = new char[0];
    char[] label = value;
  }

  String text(String value) {
    return "v=" + String.valueOf(value); // hit
  }

  String field() {
    return "l=" + String.valueOf(label); // hit
  }

  String nested(String name) {
    return "n=" + String.valueOf(length(name.toCharArray())); // hit
  }

  String sized() {
    return "s=" + String.valueOf(new char[3].length); // hit
  }

  int length(char[] given) {
    return given.length;
  }
}
