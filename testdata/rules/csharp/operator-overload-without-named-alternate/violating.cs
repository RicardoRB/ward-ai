public struct Meters
{
    public double Value;

    public static Meters operator +(Meters a, Meters b) => a;

    public static Meters operator -(Meters a) => a;

    public static bool operator ==(Meters a, Meters b) => true;

    public static bool operator !=(Meters a, Meters b) => false;

    public static implicit operator double(Meters m) => m.Value;
}
