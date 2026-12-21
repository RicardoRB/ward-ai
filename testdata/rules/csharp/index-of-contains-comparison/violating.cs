public class Finds
{
    public bool Check(string text, string part)
    {
        var a = text.IndexOf(part) >= 0;
        var b = text.IndexOf(part) != -1;
        var c = text.IndexOf(part) < 0;
        var d = text.IndexOf(part) > -1;
        return text.IndexOf(part) == -1 || a || b || c || d;
    }
}

public class Fields
{
    private string title = "name";
    public string Label { get; set; }

    public bool Check(string value, char letter)
    {
        var typed = value;
        return value.IndexOf("a") >= 0
            || value.IndexOf(letter) == -1
            || typed.IndexOf("b") < 0
            || this.title.IndexOf('c') > -1
            || Label.IndexOf(value) != -1;
    }
}
