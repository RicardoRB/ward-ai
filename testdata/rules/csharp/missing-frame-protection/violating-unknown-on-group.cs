using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

var group = app.MapGroup("/admin");
group.MapAcmeConsole();
app.Run();
