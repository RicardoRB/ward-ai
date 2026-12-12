import static com.google.common.base.Preconditions.checkNotNull;

import com.google.common.base.Preconditions;

final class Holder {
  private final Object value;
  private final Object other;

  Holder(Object value, Object other) {
    this.value = Preconditions.checkNotNull(value, "value");
    this.other = checkNotNull(other, value);
    checkNotNull(value);
    // checkNotNull(value, value);
    String text = "checkNotNull(value, value)";
  }
}
