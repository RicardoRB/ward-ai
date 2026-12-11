sealed interface Shape permits Circle, Elsewhere {}

final class Circle implements Shape {}

sealed class Base {}

final class Child extends Base {}

// sealed interface Other permits Circle {}
class Quoted {
  String text = "sealed interface Other permits Circle {}";
}
