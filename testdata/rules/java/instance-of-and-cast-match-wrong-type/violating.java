class CastWrongType {
  Integer wrong(Object o) {
    if (o instanceof String) {
      return (Integer) o;
    }
    return null;
  }

  Long other(Object o) {
    if (o instanceof Double && o != null) {
      return (Long) o;
    }
    return null;
  }
}
