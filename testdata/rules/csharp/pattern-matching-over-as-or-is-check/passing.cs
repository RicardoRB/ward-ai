public class Checker
{
    public void Pattern(object o)
    {
        if (o is string s)
        {
            Use(s);
        }
    }

    public void AsOnly(object o)
    {
        var s = o as string;
        Use(s);
    }

    public void AsAndOtherCheck(object o, int n)
    {
        var s = o as string;
        if (n > 0)
        {
            Use(s);
        }
    }

    public int Member(object o)
    {
        return ((string)o).Length;
    }

    public void CastOfOtherValue(object o, object p)
    {
        if (o is string)
        {
            string s = (string)p;
            Use(s);
        }
    }

    public void CastNotFirst(object o)
    {
        if (o is string)
        {
            Use(null);
            string s = (string)o;
        }
    }

    private void Use(string value) { }
}
