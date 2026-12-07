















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
    return Objects.equals(this.first, that.first) && Objects.equals(second, that.second);
  }
}

class Named {
  private final String name;
  private final java.util.List<String> paths;

  public String value() {
    return name;
  }

  public java.util.List<String> getResolvedPaths() {
    return this.paths;
  }

  @Override
  public boolean equals(Object o) {
    if (!(o instanceof Named)) {
      return false;
    }
    Named that = (Named) o;
    return this.name.equals(that.value()) && Objects.equals(paths, that.getResolvedPaths());
  }
}
