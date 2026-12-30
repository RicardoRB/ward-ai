using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.TestHost;

var builder = WebApplication.CreateBuilder(args);
if (args.Length > 0)
{
    builder.WebHost.UseTestServer();
}

var app = builder.Build();
app.MapShop();
app.Run();
