using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
builder.Services.AddAcmeWeb();
var app = builder.Build();

app.MapControllers();
app.Run();
