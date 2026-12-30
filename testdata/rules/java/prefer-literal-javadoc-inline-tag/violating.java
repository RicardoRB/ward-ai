/**
 * Compare a &lt; b, and {@code x &lt; y}, and <code>&amp;</code>.
 * Then &amp; again.
 */
class A {}

class Around {
  /** <a href="x">one</a> &lt; two, if a < b &amp; c > d. */
  void compare() {}
}

class Spans {
  /** When a<b &amp; c>d holds, <i title=x>this</i> &lt; that. */
  void compare() {}
}
