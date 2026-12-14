using System;

[Flags]
public enum Mix
{
    A = 1,
    B = 2,
    C = 5,
}

public class Holder
{
    [System.FlagsAttribute]
    public enum Sequence
    {
        First = 1,
        Second = 2,
        Third = 3,
        Fourth = 4,
        Sixth = 6,
        Seventh = 9,
    }
}
