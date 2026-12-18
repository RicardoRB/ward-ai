import java.util.Comparator;

class Ordering {
  Comparator<String> byLength() {
    return Comparator.comparing(String::length);
  }

  Comparator<Person> byAge() {
    return Comparator.comparing(Person::age);
  }

  Comparator<String> typedLambda() {
    return Comparator.comparing((String s) -> s.length());
  }

  record Person(String name, int age, Integer rank) {}
}
