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
        base.Dispose(disposing);
    }
}

public class Plain
{
    // protected override void Dispose(bool disposing) { }
    private string text = "protected override void Dispose(bool disposing) { }";
}
