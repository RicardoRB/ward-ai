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
