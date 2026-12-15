using System;
using System.IO;

public class Careful : IDisposable
{
    private readonly FileStream stream = new FileStream("a.log", FileMode.Create);

    public void Dispose()
    {
        stream.Dispose();
    }
}

public class Pattern : IDisposable
{
    private MemoryStream buffer = new MemoryStream();

    public void Dispose()
    {
        Dispose(true);
        GC.SuppressFinalize(this);
    }

    protected virtual void Dispose(bool disposing)
    {
        if (disposing)
        {
            buffer?.Dispose();
        }
    }
}

public class Delegating : IDisposable
{
    private MemoryStream buffer = new MemoryStream();

    public void Dispose()
    {
        Release();
    }

    private void Release()
    {
        buffer.Dispose();
    }
}

public class Borrowed : IDisposable
{
    private readonly Stream stream;

    public Borrowed(Stream stream)
    {
        this.stream = stream;
    }

    public void Dispose()
    {
    }
}

public class Inheriting : Careful
{
    private MemoryStream extra = new MemoryStream();
}

public class Plain
{
    private object gate = new object();
}
