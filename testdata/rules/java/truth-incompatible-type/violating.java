import static com.google.common.truth.Truth.assertThat;

import java.util.List;

class TruthIncompatible {
  void test(String name, Integer count, List<Long> totals) {
    assertThat(name).isEqualTo(count);
    assertThat(name).isNotEqualTo(count);
    assertThat(totals).doesNotContain(1);
  }
}
