final class Check {
  Object test(Object name) {
    return Objects.requireNonNull("name", name);
  }
  Object plain(Object name) {
    return name;
  }
  Object guava(Object name) {
    return Preconditions.checkNotNull("name", name);
  }
}
