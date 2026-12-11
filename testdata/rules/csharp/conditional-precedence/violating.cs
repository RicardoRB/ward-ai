public class A
{
    public bool M(bool x, bool y, bool z, bool w)
    {
        var a = x && y || z;
        var b = x || y && z;
        var c = x || y && z || w;
        return a;
    }
}
