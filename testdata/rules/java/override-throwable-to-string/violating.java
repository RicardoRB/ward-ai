class Failure extends Exception {
  @Override
  public String toString() {
    return "failure";
  }
}

class Broken extends IllegalStateException {
  @Override
  public String toString() {
    return "broken";
  }
}
