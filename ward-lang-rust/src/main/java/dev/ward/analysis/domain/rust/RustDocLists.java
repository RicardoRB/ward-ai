package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The documentation lints about a paragraph that continues inside a list item or a quote: the line
 * may lack the indentation or the {@code >} marker (a lazy continuation), or be indented more than
 * the item's text (overindented). The lines are read the way CommonMark reads them, for the shapes
 * rustdoc documentation uses.
 */
final class RustDocLists {
  private static final Pattern QUOTE = Pattern.compile("^( {0,3}> ?)+");
  private static final Pattern MARKER = Pattern.compile("^( {0,3})([-+*]|(\\d{1,9})[.)])( +|$)");
  private static final Pattern HEADING = Pattern.compile("^ {0,3}#{1,6}(\\s|$)");
  private static final Pattern RULE = Pattern.compile("^ {0,3}([-*_])( *\\1){2,} *$");
  private static final Pattern SETEXT = Pattern.compile("^ {0,3}(=+|-+) *$");
  private static final Pattern HTML = Pattern.compile("^ {0,3}<[A-Za-z/!?]");
  private static final Pattern DELIMITER =
      Pattern.compile("^\\s*\\|?\\s*:?-+:?\\s*(\\|\\s*:?-+:?\\s*)*\\|?\\s*$");
  private static final int CODE_INDENT = 5;
  private static final String PIPE = "|";

  private RustDocLists() {}

  /** What a scan found on one line. */
  private record Issue(boolean overindented, Span span) {}

  /** A list item or quote that a line is nested in. */
  private record Container(boolean quote, int contentColumn, int indent) {}

  /** A continuation line that lacks the indentation or the marker of its list item or quote. */
  static List<Span> lazy(final List<RustDocMarkdown.Row> rows) {
    return scan(rows).stream().filter(issue -> !issue.overindented()).map(Issue::span).toList();
  }

  /** A continuation line that is indented more than the text of its list item. */
  static List<Span> overindented(final List<RustDocMarkdown.Row> rows) {
    return scan(rows).stream().filter(Issue::overindented).map(Issue::span).toList();
  }

  private static List<Issue> scan(final List<RustDocMarkdown.Row> rows) {
    final int min = minimumIndent(rows);
    final List<Issue> issues = new ArrayList<>();
    final List<Container> stack = new ArrayList<>();
    boolean paragraph = false;
    boolean table = false;
    for (int at = 0; at < rows.size(); at++) {
      final RustDocMarkdown.Row row = rows.get(at);
      if (row.code()) {
        paragraph = false;
        continue;
      }
      if (row.blank()) {
        paragraph = false;
        table = false;
        stack.removeIf(Container::quote);
        continue;
      }
      // the raw text: a code span after a marker or at the start of a line still shapes the item
      final String text = row.line().text();
      final int indent = indent(text) - min;
      final String body = text.substring(Math.min(text.length(), min));
      final Boolean tabbed = text.substring(0, indent(text)).indexOf(
          '\t'
      ) >= 0 ? Boolean.TRUE : null;
      final Matcher quote = QUOTE.matcher(body);
      if (quote.find()) {
        table = false;
        paragraph = quoted(
            stack,
            quote.group().replaceAll("[^>]", "").length(),
            body.substring(quote.end())
        );
        continue;
      }
      if (paragraph && hasQuote(stack) && textual(body, table)) {
        if (tabbed == null) {
          issues.add(new Issue(false, row.line().span(indent(text), 1)));
        }
        continue;
      }
      final int base = base(stack, indent);
      final String rest = body.substring(Math.min(base, body.length()));
      final Matcher marker = MARKER.matcher(rest);
      final boolean interrupts = marker.find()
          && (!paragraph || canInterrupt(marker) || leavesItem(stack, indent));
      if (interrupts) {
        stack.removeIf(Container::quote);
        popTo(stack, indent);
        stack.add(nested(stack, item(marker, rest, base)));
        final String after = rest.substring(marker.end());
        paragraph = textual(after, false) && !after.isBlank();
        table = false;
      } else if (paragraph && textual(body, table)) {
        final Issue issue = continuation(row, stack, indent, tabbed, min);
        if (issue != null) {
          issues.add(issue);
        }
      } else {
        stack.removeIf(Container::quote);
        popTo(stack, indent);
        table = startsTable(rows, at);
        paragraph = !table && textual(body, false);
      }
    }
    return issues;
  }

  private static boolean quoted(final List<Container> stack, final int level, final String rest) {
    while (stack.size() > 0 && stack.get(stack.size() - 1).quote() == false) {
      stack.remove(stack.size() - 1);
    }
    long have = stack.stream().filter(Container::quote).count();
    while (have > level) {
      stack.remove(stack.size() - 1);
      have--;
    } while (have < level) {
      stack.add(new Container(true, 0, 0));
      have++;
    }
    return !rest.isBlank() && textual(rest, false);
  }

  private static Issue continuation(
      final RustDocMarkdown.Row row,
      final List<Container> stack,
      final int indent,
      final Boolean tabbed,
      final int min
  ) {
    final int expected = stack.stream().mapToInt(Container::indent).sum();
    if (stack.isEmpty() || tabbed != null || indent == expected) {
      return null;
    }
    return new Issue(indent > expected, row.line().span(min, Math.max(indent, 1)));
  }

  private static boolean hasQuote(final List<Container> stack) {
    return stack.stream().anyMatch(Container::quote);
  }

  /** A marker left of the text of the innermost item cannot continue it, so it starts a sibling. */
  private static boolean leavesItem(final List<Container> stack, final int indent) {
    return !stack.isEmpty() && !stack.get(stack.size() - 1).quote()
        && indent < stack.get(stack.size() - 1).contentColumn();
  }

  private static boolean canInterrupt(final Matcher marker) {
    final String number = marker.group(3);
    final boolean empty = marker.group(4).isEmpty() || marker.end() == marker.regionEnd();
    return !empty && (number == null || "1".equals(number));
  }

  /** The text column of the innermost item that the line is indented enough to sit inside. */
  private static int base(final List<Container> stack, final int indent) {
    for (int at = stack.size() - 1; at >= 0; at--) {
      final Container container = stack.get(at);
      if (!container.quote() && container.contentColumn() <= indent) {
        return container.contentColumn();
      }
    }
    return 0;
  }

  private static Container item(final Matcher marker, final String body, final int base) {
    final int start = base + marker.group(1).length();
    final int marked = marker.group(2).length();
    final boolean spaced = marker.end() < body.length() && marker.group(4).length() < CODE_INDENT;
    final int spaces = spaced ? marker.group(4).length() : 1;
    return new Container(false, start + marked + spaces, marked + spaces);
  }

  /** The item with its indent counted from the text of the item it sits in. */
  private static Container nested(final List<Container> stack, final Container item) {
    final int parent = stack.stream().mapToInt(Container::indent).sum();
    return new Container(false, item.contentColumn(), item.contentColumn() - parent);
  }

  private static void popTo(final List<Container> stack, final int indent) {
    while (!stack.isEmpty() && stack.get(stack.size() - 1).contentColumn() > indent
        && !stack.get(stack.size() - 1).quote()) {
      stack.remove(stack.size() - 1);
    }
  }

  private static boolean startsTable(final List<RustDocMarkdown.Row> rows, final int at) {
    if (at + 1 >= rows.size() || !rows.get(at).text().contains(PIPE)) {
      return false;
    }
    final RustDocMarkdown.Row next = rows.get(at + 1);
    return !next.code() && next.text().contains(PIPE) && DELIMITER.matcher(next.text()).matches();
  }

  private static boolean textual(final String body, final boolean table) {
    return !table
        && !HEADING.matcher(body).find()
        && !RULE.matcher(body).matches()
        && !SETEXT.matcher(body).matches()
        && !HTML.matcher(body).find();
  }

  private static int minimumIndent(final List<RustDocMarkdown.Row> rows) {
    return rows.stream()
        .filter(row -> !row.line().text().isBlank())
        .mapToInt(row -> indent(row.line().text()))
        .min()
        .orElse(0);
  }

  private static int indent(final String text) {
    int count = 0;
    while (count < text.length() && (text.charAt(count) == ' ' || text.charAt(count) == '\t')) {
      count++;
    }
    return count;
  }
}
