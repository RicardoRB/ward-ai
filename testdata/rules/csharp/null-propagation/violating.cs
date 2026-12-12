public class Names
{
    public string Length(string name, Holder holder)
    {
        var a = name != null ? name.Trim() : null;
        var b = holder == null ? null : holder.Value;
        var c = holder != null ? holder.Value : null;
        return a + b + c;
    }
}

public class Holder
{
    public string Value;
}
