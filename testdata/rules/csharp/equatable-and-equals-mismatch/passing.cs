using System;

public struct Money : IEquatable<Money>
{
    public int Cents;

    public bool Equals(Money other) => other.Cents == Cents;

    public override bool Equals(object other) => other is Money m && Equals(m);

    public override int GetHashCode() => Cents;
}

public class Tag : IEquatable<Tag>
{
    public string Name;

    public bool Equals(Tag other) => other != null && other.Name == Name;

    public override bool Equals(object other) => Equals(other as Tag);

    public override int GetHashCode() => 0;
}

public class Plain
{
    public override bool Equals(object other) => true;

    public override int GetHashCode() => 0;
}

public class Other : IEquatable<Plain>
{
    public bool Equals(Plain other) => true;
}

public class Derived : Tag
{
    public int Extra;
}

public class Stranger : Vendor.Base, IEquatable<Stranger>
{
    public bool Equals(Stranger other) => true;
}
