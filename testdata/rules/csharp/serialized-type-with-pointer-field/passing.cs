using System;

[Serializable]
public unsafe class Buffer
{
    [NonSerialized]
    private int* head;
    private static byte* shared;
    private int length;
    private IntPtr handle;
    public int Length => length;
}

public unsafe class NotSerialized
{
    private int* head;
}

[Obsolete]
public unsafe class OtherAttribute
{
    private int* head;
}

[Serializable]
public class Plain
{
    private int[] values;
}
