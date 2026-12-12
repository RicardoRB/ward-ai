@AutoValue
abstract class Card {
    abstract ImmutableList<String> tags();

    abstract String name();

    // abstract List<String> note();
    String text = "abstract List<String> note();";

    @AutoValue.Builder
    abstract static class Builder {
        abstract List<String> tags();
    }
}

abstract class Plain {
    abstract List<String> tags();
}
