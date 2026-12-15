using System;

public class Complete : IDisposable
{
    public void Dispose()
    {
        Dispose(true);
        GC.SuppressFinalize(this);
    }

    protected virtual void Dispose(bool disposing)
    {
    }
}

public sealed class Sealed : IDisposable
{
    public void Dispose()
    {
    }
}

internal class Internal : IDisposable
{
    public void Dispose()
    {
    }
}

public class Derived : Complete
{
    protected override void Dispose(bool disposing)
    {
        base.Dispose(disposing);
    }
}

public abstract class Abstract : IDisposable
{
    public void Dispose()
    {
    }

    protected abstract void Dispose(bool disposing);
}

public class NotDisposable
{
    public void Dispose()
    {
    }
}
