public struct Meters
{
    public double Value;

    public static Meters operator +(Meters a, Meters b) => a;

    public static Meters Add(Meters a, Meters b) => a;

    public static Meters operator -(Meters a) => a;

    public Meters Negate() => this;

    public static bool operator <(Meters a, Meters b) => true;

    public static bool operator >(Meters a, Meters b) => false;

    public int CompareTo(Meters other) => 0;

    public static implicit operator double(Meters m) => m.Value;

    public double ToDouble() => Value;

    public static explicit operator Meters(double v) => new Meters();

    public static Meters FromDouble(double v) => new Meters();

    private static Meters operator *(Meters a, Meters b) => a;
}

internal class Hidden
{
    public static Hidden operator +(Hidden a, Hidden b) => a;
}

public class Inheriting : Basis
{
    public static Inheriting operator +(Inheriting a, Inheriting b) => a;
}

public class Basis
{
    public static Basis Add(Basis a, Basis b) => a;
}

public class Library : Vendor.Widget
{
    public static Library operator +(Library a, Library b) => a;
}
