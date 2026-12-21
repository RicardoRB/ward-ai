public enum Permission
{
    None = 0,
    Read = 1,
    Write = 2,
    Execute = 4,
}

public class Holder
{
    public enum Style
    {
        Bold = 0x1,
        Italic = 1 << 1,
        Both = Bold | Italic,
        Underline = 1 << 3,
    }
}

public enum Access
{
    None = 0,
    Read = 1,
    Write = 2,
    ReadWrite = 3,
    Execute = 8,
}

public enum Shifts
{
    A = 1 << 0,
    B = 1 << 1,
    C = 1 << 2,
    D = 1 << 3,
}

public enum Sparse
{
    A = 8,
    B = 16,
    C = 32,
    AB = 24,
    AC = 40,
    BC = 48,
}
