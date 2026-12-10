package fixture

abstract class Screen {
  abstract fun Content()
}

class Home : Screen() {
  override fun Content() {}

  fun Do_it() {}
}
