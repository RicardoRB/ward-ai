package dev.ward.analysis.domain.rust;

import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The shape tests of {@link RustDocListScan}: what a line or marker can start, end or continue. */
final class RustDocListShapes {
  private static final Pattern HEADING = Pattern.compile("^ {0,3}#{1,6}(\\s|$)");
  private static final Pattern RULE = Pattern.compile("^ {0,3}([-*_])( *\\1){2,} *$");
  private static final Pattern SETEXT = Pattern.compile("^ {0,3}(=+|-+) *$");
  private static final Pattern HTML = Pattern.compile("^ {0,3}<[A-Za-z/!?]");
  private static final Pattern DELIMITER =
      Pattern.compile("^\\s*\\|?\\s*:?-+:?\\s*(\\|\\s*:?-+:?\\s*)*\\|?\\s*$");
  private static final int CODE_INDENT = 5;
  private static final String PIPE = "|";
  private static final String FIRST_NUMBER = "1";

  private RustDocListShapes() {}

  static boolean hasQuote(final List<RustDocLists.Container> stack) {
    return stack.stream().anyMatch(RustDocLists.Container::quote);
  }

  /** A marker left of the text of the innermost item cannot continue it, so it starts a sibling. */
  static boolean leavesItem(final List<RustDocLists.Container> stack, final int indent) {
    return !stack.isEmpty() && !stack.get(stack.size() - 1).quote()
        && indent < stack.get(stack.size() - 1).contentColumn();
  }

  static boolean canInterrupt(final Matcher marker) {
    final String number = marker.group(3);
    final boolean empty = marker.group(4).isEmpty() || marker.end() == marker.regionEnd();
    return !empty && (number == null || FIRST_NUMBER.equals(number));
  }

  /** The text column of the innermost item that the line is indented enough to sit inside. */
  static int base(final List<RustDocLists.Container> stack, final int indent) {
    for (int at = stack.size() - 1; at >= 0; at--) {
      final RustDocLists.Container container = stack.get(at);
      if (!container.quote() && container.contentColumn() <= indent) {
        return container.contentColumn();
      }
    }
    return 0;
  }

  static RustDocLists.Container item(final Matcher marker, final String body, final int base) {
    final int start = base + marker.group(1).length();
    final int marked = marker.group(2).length();
    final boolean spaced = marker.end() < body.length() && marker.group(4).length() < CODE_INDENT;
    final int spaces = spaced ? marker.group(4).length() : 1;
    return new RustDocLists.Container(false, start + marked + spaces, marked + spaces);
  }

  /** The item with its indent counted from the text of the item it sits in. */
  static RustDocLists.Container nested(
      final List<RustDocLists.Container> stack,
      final RustDocLists.Container item
  ) {
    final int parent = stack.stream().mapToInt(RustDocLists.Container::indent).sum();
    return new RustDocLists.Container(false, item.contentColumn(), item.contentColumn() - parent);
  }

  static void popTo(final List<RustDocLists.Container> stack, final int indent) {
    while (!stack.isEmpty() && stack.get(stack.size() - 1).contentColumn() > indent
        && !stack.get(stack.size() - 1).quote()) {
      stack.remove(stack.size() - 1);
    }
  }

  static boolean startsTable(final List<RustDocMarkdown.Row> rows, final int at) {
    if (at + 1 >= rows.size() || !rows.get(at).text().contains(PIPE)) {
      return false;
    }
    final RustDocMarkdown.Row next = rows.get(at + 1);
    return !next.code() && next.text().contains(PIPE) && DELIMITER.matcher(next.text()).matches();
  }

  static boolean textual(final String body, final boolean table) {
    return !table
        && !HEADING.matcher(body).find()
        && !RULE.matcher(body).matches()
        && !SETEXT.matcher(body).matches()
        && !HTML.matcher(body).find();
  }
}
