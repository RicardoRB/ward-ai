using System;

public class OnlyMessage : Exception
{
    public OnlyMessage(string message) : base(message) { }
}

public class NoInner : Exception
{
    public NoInner() { }
    public NoInner(string message) : base(message) { }
}

public class Bare : Exception { }

public class PrivateParts : Exception
{
    public PrivateParts() { }
    public PrivateParts(string message) : base(message) { }
    private PrivateParts(string message, Exception inner) : base(message, inner) { }
}
