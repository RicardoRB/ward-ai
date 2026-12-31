import java.util.Iterator;
import java.util.List;

final class Walk {
  void run(List<String> list) {
    for (Iterator<String> it = list.iterator(); it.hasNext(); ) {
      String s = it.next();
      use(s);
    }
  }
}

class OnePerStep {
  void f(List<String> names) {
    for (Iterator<String> it = names.iterator(); it.hasNext(); ) { // BAD
      if (ready()) {
        use(it.next());
      } else {
        skip(it.next());
      }
    }
  }
}
