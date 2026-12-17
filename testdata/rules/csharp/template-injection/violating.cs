using Scriban;
using HandlebarsDotNet;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public string Render()
    {
        var text = Request.Query["template"];
        var template = Template.Parse(text);
        return template.Render(new { name = "visitor" });
    }

    public object Compile()
    {
        var text = Request.Form["template"];
        return Handlebars.Compile("<p>" + text + "</p>");
    }

    public string Relay()
    {
        var text = Request.Query["template"];
        return Make(text);
    }

    private string Make(string source)
    {
        return Template.Parse(source).Render();
    }
}
