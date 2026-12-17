import java.util.Objects;

class Sample {
  String name;
  int[] values;

  @Override
  public int hashCode() {
    return Objects.hash(name.hashCode(), values.length);
  }

  int other() {
    return java.util.Objects.hash(1, values.hashCode());
  }
}
