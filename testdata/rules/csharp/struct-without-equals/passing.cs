public struct Point
{
    public int X;

    public override bool Equals(object obj)
    {
        return obj is Point;
    }

    public override int GetHashCode()
    {
        return X;
    }

    public static bool operator ==(Point left, Point right) => left.Equals(right);

    public static bool operator !=(Point left, Point right) => !left.Equals(right);
}

internal struct Hidden
{
    public int X;
}

public class NotAStruct
{
    private const string Text = "public struct Point { }";
    // public struct Point { }
}

[ValueObject<int>]
public readonly partial struct OrderId
{
}
