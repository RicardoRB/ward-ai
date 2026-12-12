public class Checks
{
    public bool Run(string value, object other)
    {
        var a = value is not null;
        var b = value is string;
        var c = other == null;
        return a && b && c;
    }

    // return value is object;
    private string text = "return value is object;";
}
