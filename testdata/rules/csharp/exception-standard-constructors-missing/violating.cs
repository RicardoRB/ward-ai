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

public class Static : Exception
{
    static Static() { }
    public Static() { }
}
