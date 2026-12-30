using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.MapGet("/price", async (HttpClient client) =>
{
    using var response = await client.GetAsync("https://example.test/price");
    return await response.Content.ReadAsStringAsync();
});
app.Run();
