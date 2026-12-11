import java.util.List;
class Arrays2 {
  String[] a(List<String> items) {
    return items.toArray(new String[0]);
  }
}

final class QuotedJavaOptimizableToArrayCall {
  // return items.toArray(new String[items.size()]);
  private String quoted = "return items.toArray(new String[items.size()]);";
}
