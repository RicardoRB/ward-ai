final class Sink {
  private final ByteArrayOutputStream buffer = new ByteArrayOutputStream();

  boolean none(List<String> items) {
    return items.size() == 0;
  }
}
