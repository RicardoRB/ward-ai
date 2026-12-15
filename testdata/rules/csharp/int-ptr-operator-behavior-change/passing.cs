using System;

public unsafe class Pointers
{
    private IntPtr handle;
    private UIntPtr size;
    private nint native;
    private nuint nativeSize;
    private long wide;
    private ulong unsignedWide;
    private int count;

    // The native integer types keep one behavior.
    public void Native()
    {
        checked
        {
            nint moved = native + 2;
            moved = native - 2;
            nuint end = nativeSize + 4;
        }
        native = (nint)wide;
        int narrow = (int)native;
        nativeSize = (nuint)unsignedWide;
    }

    // Arithmetic outside a checked context and the conversions inside one do not change.
    public void Other()
    {
        IntPtr moved = handle + 2;
        moved = handle - 2;
        UIntPtr end = size + 4;
        checked
        {
            handle = (IntPtr)wide;
            int narrow = (int)handle;
            size = (UIntPtr)unsignedWide;
        }
    }

    // Conversions from or to other types.
    public void Unrelated()
    {
        handle = (IntPtr)count;
        long total = (long)handle;
        checked
        {
            long moved = wide + 2;
            int sum = count + 2;
            IntPtr copy = handle;
        }
        unchecked
        {
            int a = (int)wide;
        }
    }
}
