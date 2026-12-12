class Lookups {
  private static final Function<String, Integer> LENGTH =
      new Function<String, Integer>() {
        @Override
        public Integer apply(String value) {
          return value.length();
        }
      };
}
