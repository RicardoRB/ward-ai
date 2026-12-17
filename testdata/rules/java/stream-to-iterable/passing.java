
import java.util.List;
import java.util.stream.Stream;

final class Walks {
  Iterable<String> many(List<String> list) {
    return list::iterator;
  }

  Iterable<String> collected(Stream<String> stream) {
    return stream.toList();
  }

  // stream::iterator is only a comment
  String text = "stream::iterator";
}
