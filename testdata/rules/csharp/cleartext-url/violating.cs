using System.Net;
using System.Net.Http;

public class Clients
{
    private static readonly string ReportsBaseUrl = "http://reports.shop-example.test/v2/";

    public string Download(HttpClient client)
    {
        return client.GetStringAsync("http://files.shop-example.test/large.json").Result;
    }

    public HttpClient Build()
    {
        return new HttpClient { BaseAddress = new System.Uri("http://api.shop-example.test/") };
    }

    public void Configure(HttpClient client)
    {
        client.BaseAddress = new("http://basket.shop-example.test");
    }

    public WebRequest Request()
    {
        return WebRequest.Create("http://203.0.113.9/status");
    }

    public HttpRequestMessage Message()
    {
        return new HttpRequestMessage(HttpMethod.Post, @"http://hooks.shop-example.test/in");
    }

    public void Grpc(Options options)
    {
        options.Address = new("http://basket.shop-example.test");
    }
}
