import java.util.Objects;

class Sample {
  String name;

  @Override
  public int hashCode() {
    return Objects.hash(name, name.length());
  }

  int a() {
    return name.hashCode();
  }

  int b() {
    return Objects.hashCode(name);
  }

  int c() {
    return Objects.hash(name.hashCode(1));
  }

  // Objects.hash(name.hashCode())
  String text = "Objects.hash(name.hashCode())";
}

class Child extends Sample {
  int extra;

  @Override
  public int hashCode() {
    return Objects.hash(super.hashCode(), extra);
  }
}
