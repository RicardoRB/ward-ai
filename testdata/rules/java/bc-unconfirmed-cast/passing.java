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
