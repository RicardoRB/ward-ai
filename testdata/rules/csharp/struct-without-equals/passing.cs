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
}

internal struct Hidden
{
    public int X;
}

public class NotAStruct
{
    // public struct Point { }
    private string text = "public struct Point { }";
}

[ValueObject<int>]
public readonly partial struct OrderId
{
}
