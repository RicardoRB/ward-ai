public class A
{
    private const string None = "";
    [Obsolete("")]
    public bool F(string text = "")
    {
        const string local = "";
        switch (text)
        {
            case "":
                return true;
        }
        return text is "" || local == text;
    }
}
