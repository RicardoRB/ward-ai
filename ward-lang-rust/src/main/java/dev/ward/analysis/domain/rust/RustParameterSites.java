package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.FlowSite;
import dev.ward.analysis.domain.ir.FlowSiteKind;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.scope.UnitScopes;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The parameters of a Rust function that a web framework fills from the request, written for Ward
 * from the documentation of axum, actix-web and rocket. A parameter whose type is a request
 * extractor ({@code Query}, {@code Path}, {@code Json}, {@code Form}, {@code RawQuery}) carries the
 * type name as annotation, also when it is destructured ({@code Query(params): Query<T>}); the
 * body of a request read as {@code String} or {@code Bytes} carries {@link #BODY} when its
 * function is async and has another extractor beside it; and a parameter of a function with a
 * route attribute ({@code #[get("/<id>")]}) carries that attribute with an {@code @} prefix, as
 * rocket fills it from the path, the query or the body. A parameter that only holds a number or a
 * boolean, and application state, carry nothing. shortcut: a handler that takes only the body
 * as {@code String} and no other extractor is not found; upgrade with type facts.
 */
final class RustParameterSites {
  /** Carried by the body of a request that a handler reads as a string or as bytes. */
  static final String BODY = "#body";

  private static final Set<String> EXTRACTORS =
      Set.of("Query", "Path", "Json", "Form", "RawQuery", "RawForm", "Multipart");
  /** The extractors that take a type argument; {@code Path} without one is {@code std::path::Path}. */
  private static final Set<String> GENERIC = Set.of("Query", "Path", "Json", "Form");
  private static final Set<String> BODY_TYPES = Set.of("String", "Bytes");
  private static final Set<String> CONTEXT =
      Set.of("State", "Extension", "HeaderMap", "Request", "Method", "Uri", "Data", "HttpRequest");
  private static final Set<String> NOT_INPUT =
      Set.of(
          "State",
          "Extension",
          "Data",
          "HttpRequest",
          "CookieJar",
          "Shutdown",
          "Config",
          "Connection",
          "Pool"
      );
  private static final Pattern ROUTE =
      Pattern.compile("^#\\[(?:\\w+::)*(get|post|put|delete|patch|head|options|route)\\(");
  private static final Pattern PLAIN_VALUE =
      Pattern.compile("^\\(?(?:(?:[iu](?:8|16|32|64|128|size)|f32|f64|bool|char),?)+\\)?$");
  private static final String PATH_SEGMENT = "typePathSegment";
  private static final String MARK = "@";

  private RustParameterSites() {}

  /** The route attributes of an item, such as {@code @get}, in source order. */
  static List<String> marks(final SyntaxNode item) {
    final List<String> marks = new ArrayList<>();
    for (final SyntaxNode attribute : RustTrees.children(item, "outerAttribute")) {
      final Matcher route = ROUTE.matcher(RustTrees.text(attribute));
      if (route.find()) {
        marks.add(MARK + route.group(1));
      }
    }
    return marks;
  }

  /**
   * The sites of the parameters of a function.
   *
   * @param function the function node
   * @param parameters its {@code functionParameters} node
   * @param marks the route attributes of the function
   * @param scopes the scopes of the file, which name the variables that a pattern binds
   * @return one site per bound variable of an input parameter, in source order
   */
  static List<FlowSite> of(
      final SyntaxNode function,
      final SyntaxNode parameters,
      final List<String> marks,
      final UnitScopes scopes
  ) {
    final List<SyntaxNode> params = RustTrees.children(parameters, "functionParam");
    final SyntaxNode qualifiers = RustTrees.child(function, "functionQualifiers");
    final boolean async = qualifiers != null && RustTrees.text(qualifiers).contains("async");
    final boolean web = params.stream().anyMatch(param -> CONTEXT.contains(typeName(param)));
    final List<FlowSite> sites = new ArrayList<>();
    for (final SyntaxNode param : params) {
      final List<String> annotations = annotations(param, marks, async && web);
      if (annotations.isEmpty()) {
        continue;
      }
      RustAccesses.parameters(scopes, param.span()).forEach(
          access -> sites.add(site(access.name(), annotations, param))
      );
    }
    return sites;
  }

  private static List<String> annotations(
      final SyntaxNode param,
      final List<String> marks,
      final boolean body
  ) {
    final String type = typeName(param);
    final String inner = innerType(param);
    final boolean plain = PLAIN_VALUE.matcher(inner.isEmpty() ? plainText(param) : inner).find();
    if (plain || NOT_INPUT.contains(type)) {
      return List.of();
    }
    if (EXTRACTORS.contains(type) && (!GENERIC.contains(type) || !inner.isEmpty())) {
      return List.of(type);
    }
    if (BODY_TYPES.contains(type) && body) {
      return List.of(BODY);
    }
    return marks;
  }

  private static FlowSite site(
      final String name,
      final List<String> annotations,
      final SyntaxNode param
  ) {
    return new FlowSite(
        FlowSiteKind.PARAMETER,
        name,
        "",
        Optional.empty(),
        annotations,
        List.of(),
        param.span()
    );
  }

  private static SyntaxNode type(final SyntaxNode param) {
    final SyntaxNode pattern = RustTrees.child(param, "functionParamPattern");
    return pattern == null ? null : RustTrees.child(pattern, "type_");
  }

  /** The last segment of the outer path of the declared type, such as {@code Query}. */
  private static SyntaxNode lastSegment(final SyntaxNode param) {
    final SyntaxNode type = type(param);
    final SyntaxNode path = type == null ? null : RustTrees.find(type, "typePath");
    final List<SyntaxNode> segments =
        path == null ? List.of() : RustTrees.children(path, PATH_SEGMENT);
    return segments.isEmpty() ? null : segments.get(segments.size() - 1);
  }

  private static String typeName(final SyntaxNode param) {
    final SyntaxNode segment = lastSegment(param);
    final SyntaxNode name = segment == null ? null : RustTrees.find(segment, "identifier");
    return name == null ? "" : RustTrees.name(name);
  }

  /** The text of the type argument of the type, without spaces, or empty. */
  private static String innerType(final SyntaxNode param) {
    final SyntaxNode segment = lastSegment(param);
    final SyntaxNode arguments =
        segment == null ? null : RustTrees.find(segment, "genericArgsTypes");
    return arguments == null ? "" : RustTrees.text(arguments).replace("&", "");
  }

  /** The text of a type without references and {@code Option}, so a number is found. */
  private static String plainText(final SyntaxNode param) {
    final SyntaxNode type = type(param);
    return type == null ? "" : RustTrees.text(type).replace("&", "");
  }
}
