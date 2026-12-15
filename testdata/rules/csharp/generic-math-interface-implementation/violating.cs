using System;
using System.Numerics;

public readonly struct MyDate : IParsable<Cash>
{
    public static MyDate Parse(string s, IFormatProvider? provider) => default;
    public static bool TryParse(string? s, IFormatProvider? provider, out MyDate result) { result = default; return false; }
}

public sealed class Meters : IAdditionOperators<Meters, Meters, Meters>, IMultiplyOperators<Feet, Feet, Feet>
{
    public static Meters operator +(Meters left, Meters right) => left;
}

public sealed class Box : INumber<Wrapper<int>>
{
}

public record Money : IAdditiveIdentity<Cash, Cash>
{
    public static Cash AdditiveIdentity => default;
}

public sealed class Feet { }

public sealed class Cash { }

public sealed class Wrapper<T> { }
