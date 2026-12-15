using System;

class Single
{
    private readonly int a;

    public override int GetHashCode() => a.GetHashCode();
}

class Combined
{
    private readonly int a;
    private readonly int b;

    public override int GetHashCode() => HashCode.Combine(a, b);
}

class Custom
{
    private readonly int a;
    private readonly int b;

    public override int GetHashCode() => a.GetHashCode() ^ Mix(b);

    private static int Mix(int value) => value * 7;
}

class Wide
{
    private readonly int a;
    private readonly string b;

    public override int GetHashCode()
    {
        var hash = a.GetHashCode();
        if (b != null)
        {
            hash ^= b.GetHashCode();
        }
        return hash;
    }
}

class NotAnOverride
{
    private readonly int a;
    private readonly int b;

    public int GetHashCode(int seed) => a.GetHashCode() ^ b.GetHashCode() ^ seed;
}
