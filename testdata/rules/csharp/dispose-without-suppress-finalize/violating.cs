using System;

public class Leaky : IDisposable
{
    public void Dispose()
    {
        Dispose(true);
    }

    protected virtual void Dispose(bool disposing) { }
}

public sealed class WithFinalizer : IDisposable
{
    public void Dispose() { }

    ~WithFinalizer() { }
}

public class ExpressionBodied : IDisposable
{
    public void Dispose() => Dispose(true);

    protected virtual void Dispose(bool disposing) { }
}
