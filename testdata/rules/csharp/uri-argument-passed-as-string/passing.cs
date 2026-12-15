using System;
using System.Net.Http;
using System.Threading.Tasks;

public class Client
{
    private readonly HttpClient http = new HttpClient();

    public async Task<string> Load(Uri address, string relative)
    {
        var page = await http.GetStringAsync(address);
        var response = await http.GetAsync(new Uri("https://example.com/items"));
        await http.PostAsync(address, new StringContent("x"));
        await http.SendAsync(new HttpRequestMessage(HttpMethod.Get, address));
        return page + response.StatusCode + Helper.GetStringAsync(relative);
    }
}

public static class Helper
{
    public static string GetStringAsync(string address) => address;

    public static void Use(Uri address) => Console.WriteLine(address);
}
