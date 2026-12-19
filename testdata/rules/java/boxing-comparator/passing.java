import java.util.Comparator;

class OrderingPassing {
  Comparator<String> byLength() {
    return Comparator.comparingInt(String::length);
  }

  Comparator<Person> byName() {
    return Comparator.comparing(Person::name);
  }

  Comparator<Person> byRank() {
    return Comparator.comparing(Person::rank);
  }

  Comparator<String> typedLambda() {
    return Comparator.comparing((String s) -> s.trim());
  }

  Comparator<String> unknown() {
    return Comparator.comparing(s -> s.length());
  }

  Comparator<Person> withComparator() {
    return Comparator.comparing(Person::age, Comparator.reverseOrder());
  }

  record Person(String name, int age, Integer rank) {}
}
