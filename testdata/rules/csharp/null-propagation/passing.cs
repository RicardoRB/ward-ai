public class Names
{
    public string Length(string name, Holder holder)
    {
        var a = name?.Trim();
        var b = holder != null ? holder.Value : "none";
        var c = name != null ? holder.Value : null;
        return a + b + c;
    }

    // var a = name != null ? name.Trim() : null;
    private string text = "name != null ? name.Trim() : null";
}

public class Holder
{
    public string Value;
}
