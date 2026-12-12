public enum Level : int
{
    Low,
    High
}

public enum Plain
{
    One
}

internal enum Hidden : byte
{
    One
}

internal class Holder
{
    public enum Inner : long
    {
        One
    }
}

// public enum Level : byte { Low }
public class Text
{
    private string text = "public enum Level : byte { Low }";
}
