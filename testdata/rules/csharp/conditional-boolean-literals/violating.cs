public class Flags
{
    public bool Check(int count, bool flag)
    {
        var a = count > 1 ? true : false;
        var b = flag ? false : true;
        return a && b;
    }
}
