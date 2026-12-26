using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
using App.Data;
namespace App.Web;

public class SearchController(IProductStore products, IOrderStore orders) : ControllerBase
{
    public IActionResult One(SqlConnection db)
    {
        products.Find(Request.Query["term"], db);
        return Ok();
    }

    public IActionResult Several(SqlConnection db)
    {
        orders.Find(Request.Query["term"], db);
        return Ok();
    }
}
