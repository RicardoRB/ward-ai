using System;

[Flags]
public enum Mode
{
    None = 0,
    A = 1,
    B = 2,
    AB = A | B,
    C = 1 << 2,
    All = A | B | C,
}

public enum Plain
{
    A = 1,
    B = 5,
}

internal enum Hidden
{
    A = 1,
    B = 5,
}

[Flags]
public enum Everything
{
    None = 0,
    A = 1,
    All = -1,
}

[Flags]
public enum Opaque
{
    A = 1,
    B = Other.Value,
    C = 5,
}
