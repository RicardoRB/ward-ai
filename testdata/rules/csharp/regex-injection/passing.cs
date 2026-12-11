using System.Text.RegularExpressions;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public bool Check(string value)
    {
        return Regex.IsMatch(value, "^[a-z]+$");
    }

    public bool Escaped(string value)
    {
        var word = Request.Query["word"];
        return Regex.IsMatch(value, Regex.Escape(word));
    }

    public bool Subject()
    {
        var text = Request.Query["text"];
        return Regex.IsMatch(text, "^[a-z]+$");
    }

    public string Show()
    {
        var pattern = Request.Query["pattern"];
        // new Regex(pattern)
        return "new Regex(" + pattern + ")";
    }
}
