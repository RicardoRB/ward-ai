using System;
using System.Net.Http;
using System.Threading.Tasks;

public class Client
{
    private readonly HttpClient http = new HttpClient();

    public async Task<string> Load(string address)
    {
        var page = await http.GetStringAsync(address);
        var response = await http.GetAsync("https://example.com/items");
        await http.PostAsync("https://example.com/items", new StringContent("x"));
        await http.PutAsync(address, new StringContent("y"));
        await http.DeleteAsync("https://example.com/items/1");
        var bytes = await http.GetByteArrayAsync(address);
        using var stream = await http.GetStreamAsync(address);
        return page + response.StatusCode + bytes.Length;
    }
}
