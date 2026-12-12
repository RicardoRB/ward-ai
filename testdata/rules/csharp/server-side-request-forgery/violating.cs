using System.Net;
using System.Net.Http;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public async Task<string> Fetch(HttpClient client)
    {
        var target = Request.Query["url"];
        return await client.GetStringAsync(target);
    }

    public string Download(WebClient web)
    {
        var target = Request.Query["file"];
        return web.DownloadString("https://" + target);
    }

    public WebResponse Open()
    {
        var target = Request.Query["host"];
        return WebRequest.Create(target).GetResponse();
    }
}
