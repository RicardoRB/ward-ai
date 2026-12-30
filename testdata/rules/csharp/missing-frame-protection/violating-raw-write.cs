using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.Run(async context => await context.Response.WriteAsync("<h1>hi</h1>"));
app.Run();
