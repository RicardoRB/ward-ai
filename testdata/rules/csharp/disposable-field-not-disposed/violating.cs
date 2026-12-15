using System;
using System.IO;

public class Forgetful : IDisposable
{
    private readonly FileStream stream = new FileStream("a.log", FileMode.Create);

    public void Dispose()
    {
        GC.SuppressFinalize(this);
    }
}

public class Partial : IDisposable
{
    private MemoryStream first = new MemoryStream();
    private MemoryStream second;

    public Partial()
    {
        this.second = new MemoryStream();
    }

    public void Dispose()
    {
        first.Dispose();
    }
}
