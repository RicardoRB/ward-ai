import java.util.List;
import java.util.Map;
import a.Outer.Inner;
import java.util.Deque;

final class DeadImport {
  List<String> names() {
    return null;
  }
}

class QualifiedOnly {
  Outer.Inner x;
}

class PlainCommentOnly {
  // Deque is mentioned here only
  int count;
}
