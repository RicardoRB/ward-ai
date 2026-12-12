import java.util.stream.Stream;

final class Walks {
  Iterable<String> once(Stream<String> stream) {
    return stream::iterator;
  }
}
