using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.UseMiddleware<Acme.Portal.PortalMiddleware>();
app.Run();
