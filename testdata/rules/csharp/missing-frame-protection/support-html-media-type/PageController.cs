using Microsoft.AspNetCore.Mvc;
using System.Net.Mime;

public class PageController : ControllerBase
{
    [HttpGet("/page")]
    public ContentResult Get()
    {
        return new ContentResult { Content = "<p>hi</p>", ContentType = MediaTypeNames.Text.Html };
    }
}
