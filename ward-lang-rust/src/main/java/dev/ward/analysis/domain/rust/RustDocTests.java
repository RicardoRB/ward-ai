package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The lints about the Rust code blocks of documentation, which rustdoc compiles as tests: a {@code
 * fn main} that wraps the whole example, and a {@code #[test]} function that rustdoc does not run.
 */
final class RustDocTests {
  private static final Pattern MAIN = Pattern.compile(
      "^\\s*(fn)\\s+main\\s*\\(\\s*\\)\\s*(->\\s*\\(\\s*\\)\\s*)?\\{"
  );
  private static final Pattern TEST = Pattern.compile("#\\s*\\[\\s*test\\s*\\]");
  private static final Pattern COMMENTS = Pattern.compile("//[^\\n]*|/\\*.*?\\*/", Pattern.DOTALL);
  private static final Pattern TAG_SEPARATOR = Pattern.compile("[,\\s]+");
  private static final char OPEN = '{';
  private static final char CLOSE = '}';

  private RustDocTests() {}

  /** The flags of a code block's info string that tell whether rustdoc compiles or runs it. */
  private record Tags(
      boolean rust,
      boolean ignore,
      boolean noRun,
      boolean compileFail,
      boolean harness
  ) {}

  /** A code block: its tags and the place of each line of its text. */
  private record Block(Tags tags, List<RustDocMarkdown.Row> rows) {}

  /** A {@code fn main() { ... }} that is the whole of a Rust code block. */
  static List<Span> neededMain(final List<RustDocMarkdown.Row> rows) {
    final List<Span> found = new ArrayList<>();
    for (final Block block : blocks(rows)) {
      if (block.tags().rust() && !block.tags().compileFail() && !block.tags().ignore()) {
        mainSpan(block).ifPresent(found::add);
      }
    }
    return found;
  }

  /** A {@code #[test]} attribute in a Rust code block that rustdoc runs without the test harness. */
  static List<Span> testAttributes(final List<RustDocMarkdown.Row> rows) {
    final List<Span> found = new ArrayList<>();
    for (final Block block : blocks(rows)) {
      final Tags tags = block.tags();
      if (tags.rust() && !tags.compileFail() && !tags.ignore() && !tags.noRun() && !tags.harness()) {
        for (final RustDocMarkdown.Row row : block.rows()) {
          final Matcher matcher = TEST.matcher(code(row.line().text()));
          while (matcher.find()) {
            found.add(row.line().span(matcher.start(), matcher.end() - matcher.start()));
          }
        }
      }
    }
    return found;
  }

  private static List<Block> blocks(final List<RustDocMarkdown.Row> rows) {
    final List<Block> blocks = new ArrayList<>();
    Tags tags = null;
    List<RustDocMarkdown.Row> body = new ArrayList<>();
    for (final RustDocMarkdown.Row row : rows) {
      if (row.info() != null) {
        tags = tags(row.info());
        body = new ArrayList<>();
      } else if (row.code() && tags != null && !closing(row)) {
        body.add(row);
      } else if (row.code() && tags != null) {
        blocks.add(new Block(tags, body));
        tags = null;
      }
    }
    return blocks;
  }

  private static boolean closing(final RustDocMarkdown.Row row) {
    final String text = row.line().text().strip();
    return text.startsWith("```") || text.startsWith("~~~");
  }

  private static Tags tags(final String info) {
    boolean rust = true;
    boolean ignore = false;
    boolean noRun = false;
    boolean compileFail = false;
    boolean harness = false;
    boolean seenRust = false;
    boolean seenOther = false;
    for (final String item : TAG_SEPARATOR.split(info)) {
      switch (item) {
        case "", "should_panic", "standalone_crate" -> seenRust |= !seenOther && !item.isEmpty();
        case "rust" -> seenRust = true;
        case "ignore" -> {
          ignore = true;
          seenRust = !seenOther;
        }
        case "no_run" -> {
          noRun = true;
          seenRust = !seenOther;
        }
        case "compile_fail" -> {
          compileFail = true;
          seenRust = !seenOther || seenRust;
        }
        case "test_harness" -> {
          harness = true;
          seenRust = !seenOther || seenRust;
        }
        default -> {
          if (item.startsWith("ignore-")) {
            seenRust = true;
          } else if (!item.startsWith("edition")) {
            seenOther = true;
          }
        }
      }
    }
    rust &= seenRust || !seenOther;
    return new Tags(rust, ignore, noRun, compileFail, harness);
  }

  private static java.util.Optional<Span> mainSpan(final Block block) {
    final StringBuilder text = new StringBuilder();
    for (final RustDocMarkdown.Row row : block.rows()) {
      text.append(code(row.line().text())).append('\n');
    }
    final Matcher matcher = MAIN.matcher(text);
    if (!matcher.find() || !wholeBlock(text, matcher.end() - 1)) {
      return java.util.Optional.empty();
    }
    final int offset = matcher.start(1);
    final int line = (int)text.substring(0, offset).chars().filter(c -> c == '\n').count();
    final RustDocMarkdown.Row row = block.rows().get(line);
    return java.util.Optional.of(
        row.line().span(offset - text.lastIndexOf("\n", offset - 1) - 1, 2)
    );
  }

  private static boolean wholeBlock(final CharSequence text, final int open) {
    int depth = 0;
    for (int at = open; at < text.length(); at++) {
      final char character = text.charAt(at);
      depth += character == OPEN ? 1 : character == CLOSE ? -1 : 0;
      if (depth == 0) {
        return text.subSequence(at + 1, text.length()).toString().isBlank();
      }
    }
    return false;
  }

  /** The text with each comment replaced by spaces, so that offsets stay the same. */
  private static String code(final String text) {
    final Matcher matcher = COMMENTS.matcher(text);
    final char[] chars = text.toCharArray();
    while (matcher.find()) {
      java.util.Arrays.fill(chars, matcher.start(), matcher.end(), ' ');
    }
    return new String(chars);
  }
}
