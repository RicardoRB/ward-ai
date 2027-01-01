using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.TestHost;

using Microsoft.Extensions.Hosting;

var host = Host.CreateDefaultBuilder(args)
    .ConfigureWebHostDefaults(web =>
    {
        web.UseTestServer();
        web.Configure(app => app.UseRouting().UseEndpoints(routes => routes.MapShop()));
    })
    .Build();
host.Run();
