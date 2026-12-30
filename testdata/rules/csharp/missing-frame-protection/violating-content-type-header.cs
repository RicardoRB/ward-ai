using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.MapGet("/raw", async (HttpContext context, string kind) =>
{
    context.Response.ContentType = kind;
    await context.Response.SendFileAsync("data.bin");
});
app.Run();
