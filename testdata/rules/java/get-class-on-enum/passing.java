enum Op {
  PLUS;

  Class<?> kind() {
    return getDeclaringClass();
  }

  Class<?> text(String s) {
    return s.getClass();
  }
}

class Plain {
  Class<?> kind() {
    return getClass();
  }
}
