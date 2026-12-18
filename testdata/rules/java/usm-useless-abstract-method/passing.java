interface Shape {
  double area();
}

abstract class Base implements Shape {
  public abstract String describe();

  public abstract String toString();
}

abstract class Annotated implements Shape {
  @Deprecated
  public abstract double area();
}

abstract class Wider implements Shape {
  public abstract int area(int precision);
}

abstract class Parent {
  abstract void run();
}

abstract class Child extends Parent {
  abstract void run();
}
