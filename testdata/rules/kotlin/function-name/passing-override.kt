package fixture

interface Screen {
  fun content()
}

class Home : Screen {
  override fun content() {}
}

class Detail : Screen {
  public override suspend fun Content() {}

  override fun content() {}
}
