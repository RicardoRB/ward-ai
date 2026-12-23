class Casts {
  String bad(Object value) {
    return (String) value;
  }
}

final class OtherClass {
  String unrelatedTest(Object value, Object other) {
    if (value.getClass() != other.getClass()) {
      return "";
    }
    return (String) value;
  }

  String testsAnother(Object value, Object other) {
    if (other.getClass() == String.class) {
      return (String) value;
    }
    return "";
  }
}
