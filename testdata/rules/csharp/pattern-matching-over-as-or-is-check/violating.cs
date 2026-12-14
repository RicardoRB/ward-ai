public class Checker
{
    public void AsThenNull(object o)
    {
        var s = o as string;
        if (s != null)
        {
            Use(s);
        }
    }

    public int AsMember(object o)
    {
        return (o as string)?.Length ?? 0;
    }

    public void IsThenCast(object o)
    {
        if (o is string)
        {
            string s = (string)o;
            Use(s);
        }
    }

    private void Use(string value) { }
}
