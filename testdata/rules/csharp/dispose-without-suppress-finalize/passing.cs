using System;

public class Careful : IDisposable
{
    public void Dispose()
    {
        Dispose(true);
        GC.SuppressFinalize(this);
    }

    protected virtual void Dispose(bool disposing) { }
}

public sealed class Sealed : IDisposable
{
    public void Dispose() { }
}

public class Derived : Careful
{
    public new void Dispose()
    {
        base.Dispose();
    }
}

public class Overrider : Base
{
    public override void Dispose() { }
}

public abstract class Base : IDisposable
{
    public virtual void Dispose() { GC.SuppressFinalize(this); }
}

public class Delegates : IDisposable
{
    public void Dispose()
    {
        Cleanup();
    }

    private void Cleanup() { GC.SuppressFinalize(this); }
}

public class NotDisposable
{
    public void Dispose() { }
}

public class UnknownBase : Missing
{
    public void Dispose() { }
}

public struct Value : IDisposable
{
    public void Dispose() { }
}

public class Explicit : IDisposable
{
    void IDisposable.Dispose() { }
}

public class WithArgument : IDisposable
{
    public void Dispose() { GC.SuppressFinalize(this); }
    public void Dispose(bool disposing) { }
}
