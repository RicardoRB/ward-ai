using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
namespace App.Web;

public class SearchController : ControllerBase
{
    public IActionResult Same(SqlConnection db)
    {
        string term = Request.Query["term"];
        ProductStore store = new ProductStore();
        store.Find(term, db);
        return Ok();
    }

    public IActionResult Enclosing(SqlConnection db)
    {
        string term = Request.Query["term"];
        OrderStore store = new OrderStore();
        store.Find(term, db);
        return Ok();
    }

    public IActionResult Global(SqlConnection db)
    {
        string term = Request.Query["term"];
        UserStore store = new UserStore();
        store.Find(term, db);
        return Ok();
    }

    public IActionResult Constant(SqlConnection db)
    {
        ProductStore store = new ProductStore();
        store.Find("fixed", db);
        return Ok();
    }
}
