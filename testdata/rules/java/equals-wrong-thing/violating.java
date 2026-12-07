import java.util.Objects;

class Sample {
  String first;
  String second;

  @Override
  public boolean equals(Object o) {
    if (!(o instanceof Sample)) {
      return false;
    }
    Sample that = (Sample) o;
    return Objects.equals(this.first, that.second);
  }
}

class Literal {
  private final String name;
  private final String label;

  public String value() {
    return label;
  }

  @Override
  public boolean equals(Object o) {
    if (!(o instanceof Literal)) {
      return false;
    }
    Literal that = (Literal) o;
    return this.name.equals(that.value());
  }
}
