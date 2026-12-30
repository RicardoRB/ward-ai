using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.MapGet("/hello", (string name) => Results.Text($"<p>{name}</p>", contentType: $"text/html"));
app.Run();
