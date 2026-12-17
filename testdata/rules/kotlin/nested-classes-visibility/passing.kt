package fixture

class Outer {
    public class Inner
}

internal class Hidden {
    class Inner
}

public class Provider internal constructor(name: String?) {
    public class Config internal constructor(name: String?)
}

class Plain internal constructor() {
    public class Settings
}
