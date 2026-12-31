import java.util.Collection;
import java.util.List;

class Casts {
  List<String> bad(Collection<String> items) {
    return (List<String>) items;
  }
}

class Unproven {
  Object other(Collection<String> items, Collection<String> seen) {
    if (seen instanceof List) {
      return ((List<String>) items).get(0);
    }
    if (items instanceof java.util.Set) {
      return ((List<String>) items).get(0);
    }
    if (!(items instanceof List)) {
      return ((List<String>) items).get(0);
    }
    return null;
  }

  Object replaced(Collection<String> items, Collection<String> seen) {
    if (items instanceof List) {
      items = seen;
      return ((List<String>) items).get(0);
    }
    return null;
  }
}

class Fetched {
  Object fetched() {
    if (next() instanceof List) {
      return ((List<String>) next()).get(0); // hit
    }
    return null;
  }

  Collection<String> next() {
    return null;
  }
}

class Held {
  private Collection<String> items;

  Object lost() {
    if (items instanceof List) {
      refill();
      return ((List<String>) items).get(0); // hit
    }
    return null;
  }

  private void refill() {
    items = new java.util.HashSet<>();
  }
}
