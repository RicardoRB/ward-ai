package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * Build scripts, whose environment holds the variables that Cargo sets from the manifest and the
 * build plan: they come from the developer's own build, not from a request.
 */
final class RustBuildScripts {
  // shortcut: a script is the file named build.rs; a custom `build = "..."` path in the manifest is
  // not read, so upgrade when a script with another name is reported.
  private static final int SINGLE_ARGUMENT = 1;
  private static final String SCRIPT_NAME = "build.rs";
  private static final Pattern ENV_READ = Pattern.compile("(?:^|.*::)env::var(?:_os)?$");
  private static final Set<String> CARGO_NAMES =
      Set.of(
          "OUT_DIR",
          "TARGET",
          "HOST",
          "NUM_JOBS",
          "OPT_LEVEL",
          "PROFILE",
          "DEBUG",
          "RUSTC",
          "RUSTDOC",
          "RUSTC_WRAPPER",
          "RUSTC_WORKSPACE_WRAPPER",
          "RUSTC_LINKER"
      );
  private static final List<String> CARGO_PREFIXES = List.of("CARGO_", "DEP_");

  private RustBuildScripts() {}

  /** Whether the file at {@code path} is a build script. */
  static boolean isBuildScript(final String path) {
    final String normal = path.replace('\\', '/');
    return SCRIPT_NAME.equals(normal.substring(normal.lastIndexOf('/') + 1));
  }

  /**
   * Whether {@code call} reads, with {@code env::var} or {@code env::var_os}, a variable that Cargo
   * sets for build scripts and names it as a string literal.
   */
  static boolean readsCargoVariable(final SyntaxNode call) {
    final List<SyntaxNode> parts = call.children();
    final String callee = RustTrees.text(parts.get(0)).replaceAll("\\s+", "");
    final SyntaxNode params = RustTrees.child(call, "callParams");
    if (!ENV_READ.matcher(callee).matches() || params == null) {
      return false;
    }
    final List<SyntaxNode> arguments = RustTrees.children(params, RustKinds.EXPRESSION);
    if (arguments.size() != SINGLE_ARGUMENT) {
      return false;
    }
    final String name = RustStringLiterals.value(RustTrees.text(arguments.get(0)));
    return name != null && isCargoName(name);
  }

  private static boolean isCargoName(final String name) {
    return CARGO_NAMES.contains(name) || CARGO_PREFIXES.stream().anyMatch(name::startsWith);
  }
}
