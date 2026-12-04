package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.FlowSite;
import dev.ward.analysis.domain.ir.FlowSiteKind;
import java.util.List;
import org.junit.jupiter.api.Test;

class RustParameterSitesTest {
  private static List<FlowSite> parameters(final String source, final String graph) {
    return RustFlowFixtures.graph(source, graph).blocks().stream()
        .flatMap(block -> block.sites().stream())
        .filter(site -> site.kind() == FlowSiteKind.PARAMETER)
        .toList();
  }

  private static List<String> described(final List<FlowSite> sites) {
    return sites.stream().map(site -> site.name() + site.annotations()).toList();
  }

  @Test
  void anExtractorIsFoundAlsoWhenAPatternTakesItApart() {
    final String source =
        """
        async fn a(Query(params): Query<P>, id: web::Path<String>, n: Path<u32>, s: State<S>, p: &Path) {}
        """;

    assertThat(described(parameters(source, "a(5)")))
        .containsExactly("params[Query]", "id[Path]");
  }

  @Test
  void aRouteAttributeMarksTheParametersThatAreNotStateOrNumbers() {
    final String source =
        """
        #[rocket::post("/x/<name>")]
        fn route(name: &str, count: u32, jar: &CookieJar<'_>) {}
        fn other(name: &str) {}
        """;

    assertThat(described(parameters(source, "route(3)"))).containsExactly("name[@post]");
    assertThat(parameters(source, "other(1)")).isEmpty();
  }

  @Test
  void aBodyStringCountsOnlyInAnAsyncHandlerWithAnotherExtractor() {
    final String source =
        """
        async fn handler(State(s): State<S>, text: String) {}
        async fn plain(text: String) {}
        fn sync(State(s): State<S>, text: String) {}
        """;

    assertThat(described(parameters(source, "handler(2)"))).containsExactly("text[#body]");
    assertThat(parameters(source, "plain(1)")).isEmpty();
    assertThat(parameters(source, "sync(2)")).isEmpty();
  }
}
