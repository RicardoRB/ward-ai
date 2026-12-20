using System;

[Flags]
public enum Permission
{
    None = 0,
    Read = 1,
    Write = 2,
    Execute = 4,
}

public enum Counting
{
    A,
    B,
    C,
    D,
}

public enum Run
{
    A = 1,
    B = 2,
    C = 3,
}

public enum Pair
{
    A = 1,
    B = 2,
}

public enum Mixed
{
    A = 1,
    B = 2,
    C = 7,
}

internal enum Hidden
{
    A = 1,
    B = 2,
    C = 4,
}

public enum FromOther
{
    A = 1,
    B = Other.Value,
    C = 4,
}

public enum Negative
{
    A = -1,
    B = 2,
    C = 4,
}

public enum Wire
{
    A = 0,
    B = 1,
    C = 2,
    D = 3,
    E = 4,
    F = 5,
    G = 8,
    H = 9,
}

public enum Sequence
{
    None = 0,
    A = 1,
    B = 2,
    C = 3,
    D = 4,
    E = 5,
    F = 6,
    G = 8,
}
