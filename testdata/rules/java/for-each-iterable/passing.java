import java.util.Iterator;
import java.util.List;

final class Walk {
  void run(List<String> list) {
    for (String s : list) {
      use(s);
    }
    for (Iterator<String> it = list.iterator(); it.hasNext(); ) {
      String s = it.next();
      if (s.isEmpty()) {
        it.remove();
      }
    }
    // for (Iterator<String> it = list.iterator(); it.hasNext(); ) { use(it.next()); }
    String text = "for (Iterator<String> it = list.iterator(); it.hasNext(); ) { use(it.next()); }";
  }
}

final class Pairs {
  void run(List<String> list) {
    for (Iterator<String> it = list.iterator(); it.hasNext(); ) {
      String key = it.next();
      String value = it.hasNext() ? it.next() : "";
      use(key + value);
    }
  }
}
