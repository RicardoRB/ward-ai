public class Names
{
    public bool Check(int value, string name, System.Text.StringBuilder text)
    {
        text.Append("\">");
        return value > 5 && name == "a";
    }

    [System.Flags]
    public enum Reason { None = 0, A = 1 << 0, B = 1 << 1 }

    public int Hash(int x)
    {
        int hash = (5381 << 16) + 5381;
        x = 5 << 16;
        x = 256 >> 2;
        x <<= 2;
        x >>= 1;
        return hash + x;
    }
}

// return 5 < value && "a" == name;
public class Ward1032
{
    public const string InAString = "return 5 < value && \"a\" == name;";
}
