using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.MapGet("/blob", (byte[] data, string type) => Results.File(data, type));
app.Run();
