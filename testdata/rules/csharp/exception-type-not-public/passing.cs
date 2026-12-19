using System;

public class PublicFailure : Exception
{
    public PublicFailure() { }
    public PublicFailure(string message) : base(message) { }
    public PublicFailure(string message, Exception inner) : base(message, inner) { }
}

internal class Derived : PublicFailure { }

internal class NotAnException { }

public class Service
{
    public class Nested : Exception
    {
        public Nested() { }
        public Nested(string message) : base(message) { }
        public Nested(string message, Exception inner) : base(message, inner) { }
    }

    protected class Guarded : Exception
    {
        public Guarded() { }
        public Guarded(string message) : base(message) { }
        public Guarded(string message, Exception inner) : base(message, inner) { }
    }

    private class Fine : PublicFailure { }
}
