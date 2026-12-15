using System;

public unsafe class Pointers
{
    private IntPtr handle;
    private UIntPtr size;
    private long wide;
    private ulong unsignedWide;

    public void CheckedArithmetic()
    {
        checked
        {
            IntPtr moved = handle + 2;
            moved = handle - 2;
            UIntPtr end = size + 4;
            void* raw = (void*)handle;
        }
        IntPtr again = checked(handle + 1);
    }

    public void UncheckedConversions()
    {
        handle = (IntPtr)wide;
        int narrow = (int)handle;
        size = (UIntPtr)unsignedWide;
        uint small = (uint)size;
    }
}
