package demo.billing;

import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
final class Invoice {
  @Nullable String note;
}

@org.jspecify.annotations.NullMarked
interface Payable {}
