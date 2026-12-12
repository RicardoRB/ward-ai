using System.Text.RegularExpressions;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public bool Check(string value)
    {
        var pattern = Request.Query["pattern"];
        return Regex.IsMatch(value, pattern);
    }

    public Regex Build()
    {
        var pattern = Request.Query["pattern"];
        return new Regex(pattern);
    }

    public Match Find(string value)
    {
        var pattern = Request.Query["pattern"];
        return Regex.Match(value, "^" + pattern);
    }
}
