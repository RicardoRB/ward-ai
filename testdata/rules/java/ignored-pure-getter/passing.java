class GettersPassing {
  String check(Proto proto, Person person, Other other) {
    String name = proto.getName();
    proto.clear();
    other.getName();
    person.helper();
    return name + person.name();
  }
}
