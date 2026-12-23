class CastsOk {
  String guarded(Object value) {
    if (value instanceof String) {
      return (String) value;
    }
    return "";
  }

  Object upcast(String value) {
    return (Object) value;
  }

  String unknown(String value) {
    return (String) value;
  }
}

final class ByClass {
  @Override
  public boolean equals(Object obj) {
    if (obj == null || getClass() != obj.getClass()) {
      return false;
    }
    return ((ByClass) obj).hashCode() == 1;
  }

  boolean reversed(Object obj) {
    if (obj == null || obj.getClass() != this.getClass()) {
      return false;
    }
    return ((ByClass) obj).hashCode() == 1;
  }

  String literal(Object value) {
    if (value.getClass() == String.class) {
      return (String) value;
    }
    return "";
  }

  boolean byEquals(Object obj) {
    if (!getClass().equals(obj.getClass())) {
      return false;
    }
    return ((ByClass) obj).hashCode() == 1;
  }

  @Override
  public int hashCode() {
    return 1;
  }
}

final class ByClassValue {
  static int sum(long[] values) {
    return values.length;
  }

  int classOfOperand(Object value) {
    if (value.getClass() == long[].class) {
      return sum((long[]) value);
    }
    return 0;
  }

  int componentType(Object value) {
    Class<?> kind = value.getClass().getComponentType();
    if (kind == long.class) {
      return sum((long[]) value);
    }
    return 0;
  }

  int leavesFirst(Object value) {
    Class<?> kind = value.getClass().getComponentType();
    if (!kind.equals(Long.TYPE)) {
      return 0;
    }
    return sum((long[]) value);
  }

  int givenKind(Class<?> kind, Object value) {
    if (kind.equals(Long.TYPE)) {
      return sum((long[]) value);
    }
    if (kind == int.class) {
      return ((int[]) value).length;
    }
    return kind == Integer.class ? (Integer) value : 0;
  }

  int primitiveOfBox(Object value) {
    Class<?> kind = value.getClass().getComponentType();
    Class<?> primitive = unboxed(kind);
    if (Long.TYPE.equals(primitive)) {
      return ((Long[]) value).length;
    }
    return 0;
  }

  static Class<?> unboxed(Class<?> box) {
    return box == Long.class ? long.class : box;
  }

  int chain(Object value) {
    Class<?> kind = value.getClass().getComponentType();
    if (kind == boolean.class) {
      return 1;
    }
    if (kind == byte.class || kind == char.class) {
      return 2;
    }
    if (kind == short.class) {
      return 3;
    }
    if (kind == int.class) {
      return 4;
    }
    if (kind == long.class) {
      return 5;
    }
    if (kind == float.class) {
      return 6;
    }
    if (kind == double.class) {
      return 7;
    }
    return ((Object[]) value).length;
  }

  String annotation(Class<?> kind, Object value) {
    if (kind.isAnnotation()) {
      return ((java.lang.annotation.Annotation) value).toString();
    }
    return "";
  }

  int assignable(Object value) {
    if (Number.class.isAssignableFrom(value.getClass())) {
      return ((Number) value).intValue();
    }
    return 0;
  }
}

final class SameClass {
  boolean sameLength(Object one, Object other) {
    if (one.getClass() != other.getClass()) {
      return false;
    }
    if (one instanceof long[]) {
      return ((long[]) one).length == ((long[]) other).length;
    }
    return one.equals(other);
  }

  boolean sameAsKnown(StringBuilder one, Object other) {
    return one.getClass() == other.getClass() && ((StringBuilder) other).length() == one.length();
  }

  int heldBy(Object one, Object other) {
    Object first = one != null ? one : other;
    if (first instanceof long[]) {
      return ((long[]) one).length;
    }
    return 0;
  }
}

final class Contained {
  int element(java.util.List<StringBuilder> known, Object value) {
    if (known.contains(value) // one of ours
        && value.hashCode() > 0) {
      return ((StringBuilder) value).length();
    }
    return 0;
  }

  int key(java.util.Map<Integer, String> known, Object value) {
    return known.containsKey(value) ? ((Number) value).intValue() : 0;
  }
}

final class Asserted {
  static void assertInstanceOf(Class<?> type, Object value) {}

  static void assertTrue(boolean condition) {}

  static Subject assertThat(Object value) {
    return new Subject();
  }

  static final class Subject {
    Subject isNotNull() {
      return this;
    }

    Subject isInstanceOf(Class<?> type) {
      return this;
    }

    void isTrue() {}
  }

  int byType(Object value) {
    assertInstanceOf(StringBuilder.class, value);
    return ((CharSequence) value).length();
  }

  int fluent(Object value) {
    assertThat(value).isNotNull().isInstanceOf(String.class);
    return ((String) value).length();
  }

  int isInstance(Object value) {
    if (!String.class.isInstance(value)) {
      return 0;
    }
    return ((String) value).length();
  }

  int assertedTrue(Object value) {
    assertThat(String.class.isInstance(value)).isTrue();
    return ((String) value).length();
  }

  int assertedInstance(Object value) {
    assertTrue(String.class.isInstance(value));
    return ((String) value).length();
  }
}

final class Assigned {
  int afterBothBranches(boolean large) {
    Object value;
    if (large) {
      value = Long.valueOf(1);
    } else {
      value = 2L;
    }
    return ((Long) value).intValue();
  }

  int element(java.util.Map<String, Object> values) {
    int sum = 0;
    for (Object key : values.keySet()) {
      sum += ((String) key).length();
    }
    return sum;
  }
}

class Query {
  protected abstract static class Conditions<T> {
    Clause isNull() {
      return (Clause) this;
    }
  }

  public static class Clause extends Conditions<String> {}
}

class Mark {
  enum Kind { START_MARK, OTHER }

  Kind kind;

  Kind kind() { return kind; }
}

class StartMark extends Mark {}

final class Checked {
  StartMark byField(Mark mark) {
    if (mark.kind == Mark.Kind.START_MARK) {
      return (StartMark) mark;
    }
    return null;
  }

  StartMark byMethod(Mark mark) {
    return mark.kind() != Mark.Kind.START_MARK ? null : (StartMark) mark;
  }

  int caught(Object value) {
    try {
      return ((String) value).length();
    } catch (final IllegalStateException | ClassCastException notText) {
      return 0;
    }
  }
}
