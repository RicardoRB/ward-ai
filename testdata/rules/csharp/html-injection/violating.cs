using Microsoft.AspNetCore.Http;
using Microsoft.AspNetCore.Mvc;

public class PageController : ControllerBase
{
    public void Show()
    {
        var name = Request.Query["name"];
        Response.Write("<p>" + name + "</p>");
    }

    public void Echo(HttpRequest request, HttpResponse response)
    {
        var text = request.Form["text"];
        response.Write(text);
    }
}
