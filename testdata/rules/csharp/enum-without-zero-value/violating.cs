using System;

public enum Level
{
    Low = 1,
    High = 2,
}

[Flags]
public enum Option
{
    Nothing = 0,
    A = 1,
}

[Flags]
public enum Twice
{
    None = 0,
    Empty = 0,
    A = 1,
}
