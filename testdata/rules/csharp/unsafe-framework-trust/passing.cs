using System.Net;
using Microsoft.AspNetCore.Html;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public IHtmlContent Greet()
    {
        var name = Request.Query["name"];
        return new HtmlString("<b>" + WebUtility.HtmlEncode(name) + "</b>");
    }

    public IHtmlContent Fixed()
    {
        return new HtmlString("<b>welcome</b>");
    }

    public string Show()
    {
        var name = Request.Query["name"];
        // new HtmlString(name)
        return "new HtmlString(" + name + ")";
    }
}
