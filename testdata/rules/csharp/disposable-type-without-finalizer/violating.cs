using System;
using System.Runtime.InteropServices;

public class NativeBuffer : IDisposable
{
    private IntPtr handle;

    public void Dispose()
    {
    }
}

public struct Window : IDisposable
{
    private UIntPtr native;

    public void Dispose()
    {
    }
}

public class Wrapped : IDisposable
{
    private HandleRef reference;

    public void Dispose()
    {
    }
}
