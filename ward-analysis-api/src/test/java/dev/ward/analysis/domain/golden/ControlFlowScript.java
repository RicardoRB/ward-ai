package dev.ward.analysis.domain.golden;

import dev.ward.analysis.domain.ir.AccessKind;
import dev.ward.analysis.domain.ir.ControlFlowBuilder;
import dev.ward.analysis.domain.ir.ControlFlowDump;
import dev.ward.analysis.domain.ir.FlowEdgeKind;
import dev.ward.analysis.domain.ir.FlowSite;
import dev.ward.analysis.domain.ir.FlowSiteKind;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.ir.VariableAccess;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.function.Consumer;

/** Runs one control-flow scenario on the real builder and returns the dump text. */
final class ControlFlowScript {
  private static final String NONE = "-";
  private static final Span SPAN = new Span(1, 1, 1, 2, 0, 1);
  private static final Map<String, FlowSiteKind> SITES =
      Map.of(
          "call",
          FlowSiteKind.CALL,
          "member",
          FlowSiteKind.MEMBER_READ,
          "write",
          FlowSiteKind.MEMBER_WRITE,
          "param",
          FlowSiteKind.PARAMETER,
          "string",
          FlowSiteKind.STRING_BUILD,
          "literal",
          FlowSiteKind.LITERAL,
          "query",
          FlowSiteKind.QUERY_PART,
          "content-type",
          FlowSiteKind.CONTENT_TYPE,
          "validated",
          FlowSiteKind.VALIDATED
      );

  private final ControlFlowBuilder builder = new ControlFlowBuilder();
  private final Map<String, Integer> blocks = new HashMap<>();
  private final Map<String, Consumer<String[]>> commands = new HashMap<>();
  private String dump = "";

  private ControlFlowScript() {
    flow();
    frames();
    records();
  }

  static String run(final List<String> lines) {
    final ControlFlowScript script = new ControlFlowScript();
    for (final String line : lines) {
      final String[] words = line.split(" ");
      script.commands.get(words[0]).accept(words);
    }
    return script.dump;
  }

  private void flow() {
    commands.put("new", w -> blocks.put(w[1], builder.newBlock()));
    commands.put("move", w -> builder.moveTo(block(w[1])));
    commands.put("edge", w -> builder.edge(block(w[1]), block(w[2]), kind(w[3])));
    commands.put("branch", w -> builder.branch(block(w[1]), block(w[2])));
    commands.put(
        "add",
        w -> builder.add(node(w[1], Integer.parseInt(w[2])), Boolean.parseBoolean(w[3]))
    );
    commands.put("build", w -> dump = ControlFlowDump.render(builder.build(w[1], SPAN)));
  }

  private void frames() {
    commands.put("push-try", w -> builder.tries().pushTry(flag(w[1]), flag(w[2])));
    commands.put("end-try-body", w -> builder.tries().endTryBody());
    commands.put("begin-catch", w -> builder.tries().beginCatch());
    commands.put("end-catch", w -> builder.tries().endCatch());
    commands.put("begin-finally", w -> builder.tries().beginFinally());
    commands.put("pop-try", w -> builder.tries().popTry());
    commands.put("return", w -> builder.tries().returnFrom());
    commands.put("throw", w -> builder.tries().throwOut());
    commands.put("push-loop", w -> builder.jumps().pushLoop(label(w[1]), block(w[2]), block(w[3])));
    commands.put("push-switch", w -> builder.jumps().pushSwitch(block(w[1])));
    commands.put("push-label", w -> builder.jumps().pushLabel(w[1], block(w[2])));
    commands.put("pop-frame", w -> builder.jumps().popFrame());
    commands.put("break", w -> builder.jumps().breakTo(label(w[1])));
    commands.put("continue", w -> builder.jumps().continueTo(label(w[1])));
    commands.put("yield", w -> builder.jumps().yieldTo());
  }

  private void records() {
    commands.put(
        "access",
        w -> builder.record(
            List.of(
                new VariableAccess(
                    w[2],
                    AccessKind.valueOf(w[1].toUpperCase(Locale.ROOT)),
                    SPAN,
                    SPAN
                )
            ),
            List.of()
        )
    );
    commands.put("site", w -> builder.record(List.of(), List.of(site(w))));
  }

  private static FlowSite site(final String... w) {
    final int argc = Integer.parseInt(w[5]);
    final List<Span> arguments = new ArrayList<>();
    for (int index = 0; index < argc; index++) {
      arguments.add(SPAN);
    }
    final List<String> annotations =
        NONE.equals(w[6]) ? List.of() : List.of(w[6].split(","));
    return new FlowSite(
        SITES.get(w[1]),
        w[2],
        NONE.equals(w[3]) ? "" : w[3],
        NONE.equals(w[4]) ? Optional.empty() : Optional.of(w[4]),
        annotations,
        arguments,
        SPAN
    );
  }

  private int block(final String name) {
    return "cur".equals(name) ? builder.current() : blocks.get(name);
  }

  private static String label(final String word) {
    return NONE.equals(word) ? null : word;
  }

  private static boolean flag(final String word) {
    return Boolean.parseBoolean(word);
  }

  private static FlowEdgeKind kind(final String word) {
    return FlowEdgeKind.valueOf(word.toUpperCase(Locale.ROOT));
  }

  private static SyntaxNode node(final String kind, final int line) {
    return new SyntaxNode(kind, new Span(line, 1, line, 2, 0, 1), Map.of(), List.of());
  }
}
