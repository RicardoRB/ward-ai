using System;

public class Complete : Exception
{
    public Complete() { }
    public Complete(string message) : base(message) { }
    public Complete(string message, Exception inner) : base(message, inner) { }
}

public class Spelled : System.Exception
{
    public Spelled() { }
    public Spelled(String message) : base(message) { }
    public Spelled(System.String message, System.Exception inner) : base(message, inner) { }
}

#nullable enable
public class Annotated : Exception
{
    public Annotated() { }
    public Annotated(string? message) : base(message) { }
    public Annotated(string? message, Exception? inner) : base(message, inner) { }
}
#nullable restore

public abstract class Template : Exception
{
    protected Template() { }
    protected Template(string message) : base(message) { }
    protected Template(string message, Exception inner) : base(message, inner) { }
}

internal class Quiet : Exception { }

public class Primary(string text) : Exception(text);

public class NotAnException
{
    public NotAnException(int code) { }
}
