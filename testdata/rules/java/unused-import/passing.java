import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.Deque;
import a.Outer.Inner;

/** Lists names and maps them; see {@link Map} for the other half. */
final class DocumentedImport {
  List<String> names() {
    return null;
  }
}

class SimpleNameUse {
  Inner x;
}

/** Calls {@link Helpers#merge(Set, Map)} and {@link #size(Deque) the size}. */
final class MemberReference {
  int size(Object o) {
    return 0;
  }
}
