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
