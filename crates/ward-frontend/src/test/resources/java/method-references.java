package example;

import java.util.List;
import java.util.function.Function;
import java.util.function.IntFunction;
import java.util.function.Supplier;

interface Named {
  default String name() {
    return "named";
  }
}

class Base {
  String label() {
    return "base";
  }
}

public class MethodReferences extends Base implements Named {
  Supplier<String> viaInterface = Named.super::name;
  Supplier<String> viaSuper = super::label;
  Supplier<String> viaThis = this::toString;
  Function<String, Integer> viaType = String::length;
  Function<List<String>, Integer> generic = List<String>::size;
  Supplier<StringBuilder> constructor = StringBuilder::new;
  IntFunction<int[]> arrayConstructor = int[]::new;
  IntFunction<String[][]> nestedArray = String[][]::new;

  class Inner {
    Supplier<String> viaOuter = MethodReferences.this::toString;
    Supplier<String> viaOuterSuper = MethodReferences.super::toString;
  }

  @Override
  public String name() {
    final Supplier<String> local = Named.super::name;
    return local.get();
  }
}
