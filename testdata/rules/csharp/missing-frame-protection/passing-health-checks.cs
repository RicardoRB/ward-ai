using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
builder.Services.AddHostedService<Worker>();
builder.Services.AddHealthChecks();
var app = builder.Build();

app.MapHealthChecks("/health");
app.Run();
