package dev.ward.analysis.domain.rust;

import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** One pass over the lines of a documentation block, tracking the lists and quotes they sit in. */
final class RustDocListScan {
  private static final Pattern QUOTE = Pattern.compile("^( {0,3}> ?)+");
  private static final Pattern MARKER = Pattern.compile("^( {0,3})([-+*]|(\\d{1,9})[.)])( +|$)");
  private static final String NOT_QUOTE = "[^>]";

  private final List<RustDocMarkdown.Row> rows;
  private final int min;
  private final List<RustDocLists.Issue> issues = new ArrayList<>();
  private final List<RustDocLists.Container> stack = new ArrayList<>();
  private boolean paragraph;
  private boolean table;

  private RustDocListScan(final List<RustDocMarkdown.Row> rows) {
    this.rows = List.copyOf(rows);
    this.min = RustDocLists.minimumIndent(rows);
  }

  /** The continuation lines of the rows that lack their indentation or marker, or overindent. */
  static List<RustDocLists.Issue> run(final List<RustDocMarkdown.Row> rows) {
    final RustDocListScan scan = new RustDocListScan(rows);
    for (int at = 0; at < rows.size(); at++) {
      scan.step(at);
    }
    return scan.issues;
  }

  private void step(final int at) {
    final RustDocMarkdown.Row row = rows.get(at);
    if (row.code()) {
      paragraph = false;
    } else if (row.blank()) {
      paragraph = false;
      table = false;
      stack.removeIf(RustDocLists.Container::quote);
    } else {
      text(row, at);
    }
  }

  private void text(final RustDocMarkdown.Row row, final int at) {
    // the raw text: a code span after a marker or at the start of a line still shapes the item
    final String text = row.line().text();
    final int indent = RustDocLists.indent(text) - min;
    final String body = text.substring(Math.min(text.length(), min));
    final boolean tabbed = text.substring(0, RustDocLists.indent(text)).indexOf('\t') >= 0;
    final Matcher quote = QUOTE.matcher(body);
    if (quote.find()) {
      table = false;
      paragraph = quoted(
          quote.group().replaceAll(NOT_QUOTE, "").length(),
          body.substring(quote.end())
      );
    } else if (paragraph && RustDocListShapes.hasQuote(stack)
        && RustDocListShapes.textual(body, table)) {
      if (!tabbed) {
        issues.add(new RustDocLists.Issue(false, row.line().span(RustDocLists.indent(text), 1)));
      }
    } else {
      listLine(row, at, body, indent, tabbed);
    }
  }

  private boolean quoted(final int level, final String rest) {
    while (!stack.isEmpty() && !stack.get(stack.size() - 1).quote()) {
      stack.remove(stack.size() - 1);
    }
    long have = stack.stream().filter(RustDocLists.Container::quote).count();
    while (have > level) {
      stack.remove(stack.size() - 1);
      have--;
    } while (have < level) {
      stack.add(new RustDocLists.Container(true, 0, 0));
      have++;
    }
    return !rest.isBlank() && RustDocListShapes.textual(rest, false);
  }

  private void listLine(
      final RustDocMarkdown.Row row,
      final int at,
      final String body,
      final int indent,
      final boolean tabbed
  ) {
    final int base = RustDocListShapes.base(stack, indent);
    final String rest = body.substring(Math.min(base, body.length()));
    final Matcher marker = MARKER.matcher(rest);
    final boolean interrupts = marker.find()
        && (!paragraph || RustDocListShapes.canInterrupt(marker)
            || RustDocListShapes.leavesItem(stack, indent));
    if (interrupts) {
      startItem(marker, rest, base, indent);
    } else if (paragraph && RustDocListShapes.textual(body, table)) {
      continuation(row, indent, tabbed);
    } else {
      stack.removeIf(RustDocLists.Container::quote);
      RustDocListShapes.popTo(stack, indent);
      table = RustDocListShapes.startsTable(rows, at);
      paragraph = !table && RustDocListShapes.textual(body, false);
    }
  }

  private void startItem(
      final Matcher marker,
      final String rest,
      final int base,
      final int indent
  ) {
    stack.removeIf(RustDocLists.Container::quote);
    RustDocListShapes.popTo(stack, indent);
    stack.add(RustDocListShapes.nested(stack, RustDocListShapes.item(marker, rest, base)));
    final String after = rest.substring(marker.end());
    paragraph = RustDocListShapes.textual(after, false) && !after.isBlank();
    table = false;
  }

  private void continuation(final RustDocMarkdown.Row row, final int indent, final boolean tabbed) {
    final int expected = stack.stream().mapToInt(RustDocLists.Container::indent).sum();
    if (!stack.isEmpty() && !tabbed && indent != expected) {
      issues.add(
          new RustDocLists.Issue(indent > expected, row.line().span(min, Math.max(indent, 1)))
      );
    }
  }
}
