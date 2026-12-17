public class Texts
{
    public bool Blank(string text)
    {
        return string.IsNullOrEmpty(text);
    }

    public bool Zero(string text)
    {
        return text.Length == 0;
    }

    public bool Other(string text)
    {
        return text == "none";
    }

    // return text == "";
    private string note = "text == \"\"";
}
