import java.util.List;
import java.util.Map;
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
