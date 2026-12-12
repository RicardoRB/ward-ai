using Scriban;
using HandlebarsDotNet;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public string Render()
    {
        var name = Request.Query["name"];
        var template = Template.Parse("Hello {{ name }}");
        return template.Render(new { name });
    }

    public object Compile()
    {
        return Handlebars.Compile("<p>{{message}}</p>");
    }

    public string Show()
    {
        var text = Request.Query["template"];
        // Template.Parse(text)
        return "Template.Parse(" + text + ")";
    }
}
