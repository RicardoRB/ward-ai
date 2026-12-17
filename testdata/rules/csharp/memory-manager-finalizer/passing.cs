using System;
using System.Buffers;

public sealed class SafeBytes : MemoryManager<byte>
{
    public override Span<byte> GetSpan() => default;

    public override MemoryHandle Pin(int elementIndex = 0) => default;

    public override void Unpin()
    {
    }

    protected override void Dispose(bool disposing)
    {
    }
}

// A finalizer on a class that is not a memory manager.
public class Handle
{
    ~Handle()
    {
    }
}

public class Wrapper : IDisposable
{
    ~Wrapper()
    {
    }

    public void Dispose()
    {
    }
}

// A type of the project that has the same name.
public abstract class MemoryManager<T>
{
}

public class Mine : MemoryManager<int>
{
    ~Mine()
    {
    }
}
