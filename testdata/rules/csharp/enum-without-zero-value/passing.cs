using System;

public enum Level
{
    None,
    Low,
    High,
}

public enum Start
{
    Low = 0,
    High = 1,
}

public enum Implicit
{
    Low = -1,
    Zero,
    High,
}

[Flags]
public enum Option
{
    None = 0,
    A = 1,
}

[Flags]
public enum NoZero
{
    A = 1,
    B = 2,
}

internal enum Hidden
{
    Low = 1,
}

public enum Opaque
{
    Low = Other.Value,
}

public enum Empty
{
}
