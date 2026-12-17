class Point
{
    private readonly int x;
    private readonly string label;
    private readonly long stamp;

    public override int GetHashCode()
    {
        return x.GetHashCode() ^ label.GetHashCode();
    }
}

class Pair
{
    private readonly int a;
    private readonly int b;

    public override int GetHashCode() => unchecked((a.GetHashCode() * 397) ^ b.GetHashCode());
}

class Triple
{
    private readonly int a;
    private readonly string b;
    private readonly long c;

    public override int GetHashCode()
    {
        int hash = 17;
        hash = hash * 31 + a.GetHashCode();
        hash = hash * 31 + b.GetHashCode();
        hash = hash * 31 + c.GetHashCode();
        return hash;
    }
}
