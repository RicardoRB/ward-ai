using System;

public class Plain : IDisposable
{
    public void Dispose()
    {
    }
}

public class Hidden : IDisposable
{
    public void Dispose()
    {
        Dispose(true);
    }

    private void Dispose(bool disposing)
    {
    }
}

public class Closed : IDisposable
{
    public void Dispose()
    {
    }

    protected void Dispose(bool disposing)
    {
    }
}
