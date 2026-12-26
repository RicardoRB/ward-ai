interface Shape {
  double area();

  void scale(int factor, String unit);
}

abstract class Base implements Shape {
  public abstract double area();

  public abstract void scale(int factor, String unit);
}
