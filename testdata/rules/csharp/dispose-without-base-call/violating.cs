using System;

public class Base : IDisposable
{
    public void Dispose() { Dispose(true); }

    protected virtual void Dispose(bool disposing) { }
}

public class Derived : Base
{
    protected override void Dispose(bool disposing)
    {
        Console.WriteLine("closing");
    }
}

public class Unrelated : Base
{
    private Unrelated other;

    protected override void Dispose(bool disposing) // stays
    {
        other.Release(disposing);
        Log();
    }

    private void Release(bool disposing)
    {
        base.Dispose(disposing);
    }

    private void Log() { }
}
