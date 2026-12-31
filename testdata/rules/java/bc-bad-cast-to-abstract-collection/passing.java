import java.util.Collection;
import java.util.List;

class CastsOk {
  Object good(Collection<String> items) {
    return (Object) items;
  }

  List<String> other(Object items) {
    return (List<String>) items;
  }
}

class Guarded {
  Object first(Collection<String> items) {
    if (items instanceof List) {
      return ((List<String>) items).get(0);
    }
    return items instanceof List<String> ? ((List<String>) items).get(1) : null;
  }

  Object early(Collection<String> items) {
    if (!(items instanceof java.util.List)) {
      return null;
    }
    return ((List<String>) items).get(0);
  }
}

class Kept {
  private Collection<String> items;
  private final Collection<String> fixed = null;

  Object read() {
    if (items instanceof List) {
      log();
      items.size();
      return ((List<String>) items).get(0);
    }
    if (fixed instanceof List) {
      refill();
      return ((List<String>) fixed).get(0);
    }
    return null;
  }

  private void log() {}

  private void refill() {
    items = null;
  }
}
