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
