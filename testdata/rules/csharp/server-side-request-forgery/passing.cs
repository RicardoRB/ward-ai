using System.Net;
using System.Net.Http;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public async Task<string> Fetch(HttpClient client)
    {
        var id = int.Parse(Request.Query["id"]);
        return await client.GetStringAsync("https://orders.example-shop.test/api/orders/" + id);
    }

    public async Task<string> Fixed(HttpClient client)
    {
        return await client.GetStringAsync("https://orders.example-shop.test/api/status");
    }

    public string Show()
    {
        var target = Request.Query["url"];
        // client.GetStringAsync(target)
        return "client.GetStringAsync(" + target + ")";
    }
}
