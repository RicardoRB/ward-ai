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

final class OtherKinds {
  int anotherElement(Object value) {
    Class<?> kind = value.getClass().getComponentType();
    if (kind == long.class) {
      return ((int[]) value).length;
    }
    return 0;
  }

  int boxIsNoPrimitive(Object value) {
    Class<?> kind = value.getClass().getComponentType();
    if (kind == Long.class) {
      return ((long[]) value).length;
    }
    return 0;
  }

  int kindOfAnother(Object value, Object other) {
    Class<?> kind = other.getClass().getComponentType();
    if (kind == long.class) {
      return ((long[]) value).length;
    }
    return 0;
  }

  int notLeft(Class<?> kind, Object value) {
    if (kind != long.class) {
      System.out.println(kind);
    }
    return ((long[]) value).length;
  }

  int changedAfterTest(Class<?> kind, Object value, Object other) {
    if (kind == long.class) {
      value = other;
      return ((long[]) value).length;
    }
    return 0;
  }

  int shortChain(Object value) {
    Class<?> kind = value.getClass().getComponentType();
    if (kind == int.class) {
      return 1;
    }
    if (kind == long.class) {
      return 2;
    }
    return ((Object[]) value).length;
  }

  int onlyOneTested(Object one, Object other) {
    if (one instanceof long[]) {
      return ((long[]) one).length + ((long[]) other).length;
    }
    return 0;
  }

  int comparedWithoutLeaving(Object one, Object other) {
    if (one.getClass() != other.getClass()) {
      System.out.println("differ");
    }
    if (one instanceof long[]) {
      return ((long[]) other).length;
    }
    return 0;
  }

  int secondChoice(Object one, Object other) {
    Object first = one != null ? one : other;
    if (first instanceof long[]) {
      return ((long[]) other).length;
    }
    return 0;
  }

  int widerElement(java.util.List<CharSequence> known, Object value) {
    if (known.contains(value)) {
      return ((String) value).length();
    }
    return 0;
  }

  int notContained(java.util.List<String> known, Object value) {
    if (known.contains(value)) {
      return 0;
    }
    return ((String) value).length();
  }
}

final class AssertedOther {
  static void assertInstanceOf(Class<?> type, Object value) {}

  int widerType(Object value) {
    assertInstanceOf(CharSequence.class, value);
    return ((String) value).length();
  }

  int anotherValue(Object value, Object other) {
    assertInstanceOf(String.class, other);
    return ((String) value).length();
  }

  int assertedLater(Object value) {
    int length = ((String) value).length();
    assertInstanceOf(String.class, value);
    return length;
  }

  int oneBranchAssigns(boolean large, Object given) {
    Object value = given;
    if (large) {
      value = Long.valueOf(1);
    }
    return ((Long) value).intValue();
  }

  int writtenInLoop(java.util.List<Object> given) {
    Object value = "";
    int sum = 0;
    for (int i = 0; i < given.size(); i++) {
      sum += ((String) value).length();
      value = given.get(i);
    }
    return sum;
  }
}

class Fluent {
  End asEnd() {
    return (End) this;
  }
}

class End extends Fluent {}
