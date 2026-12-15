using System;

[Serializable]
public unsafe class Buffer
{
    private int* head;
    public byte* Tail { get; set; }
}

[Serializable]
public unsafe struct Cursor
{
    private long* position;
}

[Serializable]
public partial class Split
{
}

public unsafe partial class Split
{
    private char* text;
}
