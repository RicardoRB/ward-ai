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
