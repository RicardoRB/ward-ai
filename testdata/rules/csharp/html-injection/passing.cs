using System.Net;
using Microsoft.AspNetCore.Http;
using Microsoft.AspNetCore.Mvc;

public class PageController : ControllerBase
{
    public void Show()
    {
        var name = Request.Query["name"];
        Response.Write("<p>" + WebUtility.HtmlEncode(name) + "</p>");
        Response.Write("<p>fixed</p>");
    }

    public void Count()
    {
        var count = int.Parse(Request.Query["count"]);
        Response.Write("<p>" + count + "</p>");
    }
}
