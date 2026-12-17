public class Texts
{
    public bool Blank(string text)
    {
        return text == "";
    }

    public bool NotBlank(string text)
    {
        return text != string.Empty;
    }

    public bool Reversed(string text)
    {
        return "" == text;
    }
}
