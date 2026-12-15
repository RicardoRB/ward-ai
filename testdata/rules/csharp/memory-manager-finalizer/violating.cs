using System;
using System.Buffers;

public sealed class NativeBytes : MemoryManager<byte>
{
    private readonly IntPtr pointer;

    public NativeBytes(IntPtr pointer)
    {
        this.pointer = pointer;
    }

    ~NativeBytes()
    {
        Release();
    }

    public override Span<byte> GetSpan() => default;

    public override MemoryHandle Pin(int elementIndex = 0) => default;

    public override void Unpin()
    {
    }

    protected override void Dispose(bool disposing)
    {
        Release();
    }

    private void Release()
    {
    }
}
