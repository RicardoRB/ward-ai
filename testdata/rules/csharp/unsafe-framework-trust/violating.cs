using Microsoft.AspNetCore.Html;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public IHtmlContent Greet()
    {
        var name = Request.Query["name"];
        return new HtmlString("<b>" + name + "</b>");
    }

    public string Raw(Microsoft.AspNetCore.Mvc.Rendering.IHtmlHelper Html)
    {
        var note = Request.Form["note"];
        return Html.Raw(note).ToString();
    }

    public IHtmlContent Relay()
    {
        var name = Request.Query["name"];
        return Wrap(name);
    }

    private IHtmlContent Wrap(string text)
    {
        return new HtmlString(text);
    }
}
