using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.MapGet("/asset", (string name) => Results.File(name, MimeOf(name)));

static string MimeOf(string name)
{
    return name.EndsWith(".png") ? "image/png" : Lookup(name);
}

app.Run();
