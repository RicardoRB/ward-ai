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
