import static com.google.common.truth.Truth.assertThat;

import java.util.List;

class TruthPassing {
  void test(String name, CharSequence text, Long total, List<Long> totals) {
    assertThat(name).isEqualTo(text);
    assertThat(name).isEqualTo(name);
    assertThat(totals).contains(total);
    assertThat(totals).contains(1L);
    assertThat(name).isEqualTo(null);
    assertThat(name).isNotEmpty();
  }
}
