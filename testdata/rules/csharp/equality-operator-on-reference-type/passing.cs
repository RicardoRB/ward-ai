public struct Amount
{
    public static bool operator ==(Amount left, Amount right) => true;

    public static bool operator !=(Amount left, Amount right) => false;
}

internal class Hidden
{
    public static bool operator ==(Hidden left, Hidden right) => true;

    public static bool operator !=(Hidden left, Hidden right) => false;
}

public class Plain
{
    public static Plain operator +(Plain left, Plain right) => left;
}

public record Point(int X);
