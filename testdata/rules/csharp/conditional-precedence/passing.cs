public class A
{
    public bool M(bool x, bool y, bool z)
    {
        var a = (x && y) || z;
        var b = x || (y && z);
        var c = x && y && z;
        var d = x || y || z;
        var e = x && (y || z);
        // var f = x && y || z;
        var g = "x && y || z";
        return a;
    }
}
