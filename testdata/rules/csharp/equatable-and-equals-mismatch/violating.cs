using System;

public struct Money
{
    public int Cents;

    public override bool Equals(object other) => other is Money m && m.Cents == Cents;

    public override int GetHashCode() => Cents;
}

public class Tag : IEquatable<Tag>
{
    public string Name;

    public bool Equals(Tag other) => other != null && other.Name == Name;
}

public struct Point : IEquatable<Point>
{
    public int X;

    public bool Equals(Point other) => other.X == X;
}
