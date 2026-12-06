
class Concrete extends Plain {
}

class Hashed extends Shape {
}

class Own extends Shape {
  public int hashCode() {
    return 1;
  }
}

class Plain {
}
abstract class Shape {
  public boolean equals(Object o) { return true; }
  public int hashCode() { return 0; }
}
