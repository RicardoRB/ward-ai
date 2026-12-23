//! Whether a call needs the array it passes as its variadic argument, as the resolver finds it
//! among the overloads, the own and the inherited ones (#1373).
#[path = "common/probe.rs"]
mod probe;

use probe::Probe;

const SOURCE: &str = r#"
import static other.Tools.pick;

class Base {
  static void inherited(int... values) {}
}

class Box {
  Box(Object... values) {}
  Box(Object value) {}
}

class App extends Base {
  static void flags(boolean... values) {}
  static void flags(Boolean... values) {}
  static void one(Object value) {}
  static void one(Object... values) {}
  static void some(Object... values) {}
  static void pair(Object first, Object second) {}
  static void pair(Object... values) {}
  static void bytes(byte... values) {}
  static void words(String... values) {}
  static void rows(String[]... values) {}
  static void inherited(Integer... values) {}

  void run(Object[] held, String word) {
    flags(new boolean[] {true});
    flags(new Boolean[] {false, false});
    one(new Object[] {"single"});
    some(new Object[] {null});
    some(new Object[] {held});
    pair(new Object[] {"a", "b"});
    bytes(new byte[] {1});
    inherited(new int[] {2});
    pick(new String[] {"picked"});
    new Box(new Object[] {"boxed"});

    some(new Object[] {word, null});
    some(new Object[] {});
    words(new String[] {"w", word});
    rows(new String[][] {{"r"}});
    pair(new Object[] {"a", "b", "c"});
    new Box(new Object[] {"x", "y"});
  }
}
"#;

const TOOLS: &str = r"
package other;

public class Tools {
  public static void pick(String... values) {}
  public static void pick(Object value) {}
  public static void pick(String value) {}
}
";

#[test]
fn an_array_that_chooses_the_method_is_needed_and_one_that_does_not_is_not() {
    let probe = Probe::new(SOURCE, &[("other.Tools", TOOLS)]);
    let needed = |call: &str| {
        let span = probe.span(call);
        probe.at(&span).varargs_array_needed(&span)
    };
    for call in [
        "flags(new boolean[] {true})",
        "flags(new Boolean[] {false, false})",
        "one(new Object[] {\"single\"})",
        "some(new Object[] {null})",
        "some(new Object[] {held})",
        "pair(new Object[] {\"a\", \"b\"})",
        "bytes(new byte[] {1})",
        "inherited(new int[] {2})",
        "pick(new String[] {\"picked\"})",
        "new Box(new Object[] {\"boxed\"})",
    ] {
        assert!(needed(call), "{call}");
    }
    for call in [
        "some(new Object[] {word, null})",
        "some(new Object[] {})",
        "words(new String[] {\"w\", word})",
        "rows(new String[][] {{\"r\"}})",
        "pair(new Object[] {\"a\", \"b\", \"c\"})",
        "new Box(new Object[] {\"x\", \"y\"})",
    ] {
        assert!(probe.call(call).is_some(), "{call} resolves");
        assert!(!needed(call), "{call}");
    }
}
