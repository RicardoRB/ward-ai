using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

if (app.Environment.IsDevelopment() || app.Configuration["Docs"] == "on")
{
    app.UseSwaggerUI();
}
app.Run();
