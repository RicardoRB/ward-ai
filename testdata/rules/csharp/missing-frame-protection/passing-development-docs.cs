using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.MapApiDocs();
if (app.Environment.IsDevelopment() && builder.Configuration["Docs"] == "on")
{
    app.UseSwaggerUI();
    app.UseDeveloperExceptionPage();
}
app.Run();
