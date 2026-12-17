class Failure extends Exception {
  @Override
  public String getMessage() {
    return "failure";
  }
}

class Plain {
  // public String toString() on an exception in a comment
  @Override
  public String toString() {
    return "class Failure extends Exception { public String toString() }";
  }
}

class Parent extends Exception {
  String toString(int width) {
    return "";
  }
}
