import java.util.List;

class Docs<T> {
  /** Returns whether {@code x < 10} or x &lt; 10 &amp; more. */
  boolean small(int x) {
    return x < 10;
  }

  /**
   * Returns a {@code List<String>} of <b>names</b>.
   *
   * <pre>{@code
   * List<String> names = a < b ? x : y;
   * }</pre>
   *
   * @param <T> the element type
   * @return the names, see {@link List#of()} and &#60;
   */
  <E> List<String> names() {
    // List<String> and x < 10 in a comment
    String text = "x < 10 & List<String>";
    return null;
  }
}
