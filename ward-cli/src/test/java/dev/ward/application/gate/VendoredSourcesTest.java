package dev.ward.application.gate;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.ir.AnalysisLanguage;
import dev.ward.analysis.domain.ir.SourceUnit;
import java.util.List;
import org.junit.jupiter.api.Test;

class VendoredSourcesTest {
  private static final String OWN = "src/app.ts";
  private static final int VENDORED_COUNT = 5;

  private static SourceUnit unit(final String path) {
    return new SourceUnit(path, AnalysisLanguage.TYPESCRIPT, "");
  }

  @Test
  void recognisesVendoredFoldersAndMinifiedScriptsAtAnyDepth() {
    assertThat(VendoredSources.isVendored("vendor/lib.js")).isTrue();
    assertThat(VendoredSources.isVendored("web/static/vendor/jquery.js")).isTrue();
    assertThat(VendoredSources.isVendored("third_party/zlib/z.js")).isTrue();
    assertThat(VendoredSources.isVendored("a/third-party/b.ts")).isTrue();
    assertThat(VendoredSources.isVendored("bower_components/x/y.js")).isTrue();
    assertThat(VendoredSources.isVendored("assets/app.min.js")).isTrue();
    assertThat(VendoredSources.isVendored("assets/app.min.mjs")).isTrue();
  }

  @Test
  void keepsTheProjectsOwnSources() {
    assertThat(VendoredSources.isVendored(OWN)).isFalse();
    assertThat(VendoredSources.isVendored("src/vendorsearch/index.ts")).isFalse();
    assertThat(VendoredSources.isVendored("src/vendor.ts")).isFalse();
    assertThat(VendoredSources.isVendored("src/admin.js")).isFalse();
    assertThat(VendoredSources.isVendored("src/minimal.js")).isFalse();
  }

  @Test
  void keepsAPackageNamedVendorInLanguagesThatDoNotCopySources() {
    assertThat(VendoredSources.isVendored("src/main/java/com/acme/vendor/Invoice.java")).isFalse();
    assertThat(VendoredSources.isVendored("app/src/main/kotlin/shop/vendor/Order.kt")).isFalse();
    assertThat(VendoredSources.isVendored("Sources/Shop/Vendor/third_party/Cart.swift")).isFalse();
    assertThat(VendoredSources.isVendored("pkg/_vendor/third_party/lib.py")).isTrue();
  }

  @Test
  void splitsTheUnitsAndCountsTheSkippedOnes() {
    final VendoredSources.Split split =
        VendoredSources.split(
            List.of(
                unit("vendor/a.js"),
                unit(OWN),
                unit("x/vendors/b.js"),
                unit("third_party/c.js"),
                unit("lib.min.js"),
                unit("bower_components/d.js")
            )
        );

    assertThat(split.kept()).extracting(SourceUnit::path).containsExactly(OWN);
    assertThat(split.skipped()).isEqualTo(VENDORED_COUNT);
  }
}
