using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Routing;

public static class Orders
{
    public static RouteGroupBuilder MapOrders(this RouteGroupBuilder group)
    {
        group.MapGet("/orders", () => 1);
        return group;
    }
}
