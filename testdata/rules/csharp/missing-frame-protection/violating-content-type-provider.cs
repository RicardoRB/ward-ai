using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.MapGet("/asset", (string name, IContentTypes types) =>
{
    types.TryGetContentType(name, out var kind);
    return Results.Ok(kind);
});
app.Run();
