class Plain {
  int value;

  int value() {
    return value;
  }
}

class Empty {}

@Builder
class OwnBuilder {
  int value;
}
