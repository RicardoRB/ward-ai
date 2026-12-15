using System;

public class WithFinalizer : IDisposable
{
    private IntPtr handle;

    ~WithFinalizer()
    {
    }

    public void Dispose()
    {
    }
}

public class NotDisposable
{
    private IntPtr handle;
}

public class OnlyManaged : IDisposable
{
    private object data;

    public void Dispose()
    {
    }
}

public class Shared : IDisposable
{
    private static IntPtr handle;

    public void Dispose()
    {
    }
}

public class Pointers : IDisposable
{
    private IntPtr[] handles;

    public void Dispose()
    {
    }
}
