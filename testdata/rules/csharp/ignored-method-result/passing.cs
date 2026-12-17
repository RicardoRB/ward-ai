public class Texts
{
    public string Clean(string value)
    {
        value = value.Trim();
        var upper = value.ToUpper();
        return upper.Substring(1);
    }

    // value.Trim();
    private string text = "value.Trim();";
}
