using System;
using System.Numerics;

public readonly struct MyDate : IParsable<MyDate>
{
    public static MyDate Parse(string s, IFormatProvider? provider) => default;
    public static bool TryParse(string? s, IFormatProvider? provider, out MyDate result) { result = default; return false; }
}

public sealed class Meters : IAdditionOperators<Meters, Meters, Meters>, IMultiplyOperators<Meters, Meters, Meters>
{
    public static Meters operator +(Meters left, Meters right) => left;
}

public sealed class Box<T> : INumber<Box<T>>
{
}

public record Money : IAdditiveIdentity<Money, Money>
{
    public static Money AdditiveIdentity => default;
}

// An interface that only forwards the self type, and a type parameter used as the self type.
public interface IUnit<TSelf> : INumber<TSelf> where TSelf : IUnit<TSelf>
{
}

public sealed class Generic<TSelf> : IParsable<TSelf>
{
}

// Not generic math: the first argument of these is not a self type.
public sealed class Same : IEquatable<Other>, IComparable<Other>
{
    public bool Equals(Other? other) => false;
    public int CompareTo(Other? other) => 0;
}

public sealed class Other { }

// A generic math interface used as a constraint, not implemented.
public static class Sum
{
    public static T Add<T>(T left, T right) where T : INumber<T> => left + right;
}
