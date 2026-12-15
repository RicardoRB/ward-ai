using System;

public class Version1 : IComparable<Version1>
{
    public int CompareTo(Version1 other) => 0;
}

public struct Money : IComparable
{
    public int CompareTo(object other) => 0;

    public static bool operator <(Money a, Money b) => true;
    public static bool operator >(Money a, Money b) => false;
}
