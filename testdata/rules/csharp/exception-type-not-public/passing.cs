using System;

public class PublicFailure : Exception { }

internal class Derived : PublicFailure { }

internal class NotAnException { }

public class Service
{
    public class Nested : Exception { }

    protected class Guarded : Exception { }

    private class Fine : PublicFailure { }
}
