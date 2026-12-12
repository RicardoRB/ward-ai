public class Flags
{
    public bool Check(int count, bool flag)
    {
        var a = count > 1;
        var b = flag ? count > 2 : false;
        var c = flag ? true : flag;
        var d = flag ? 1 : 2;
        return a && b && c && d > 0;
    }

    // var a = flag ? true : false;
    private string text = "flag ? true : false";
}
