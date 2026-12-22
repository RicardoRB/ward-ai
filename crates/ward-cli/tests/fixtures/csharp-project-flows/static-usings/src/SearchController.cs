using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
using static App.Data.Shell;
using static App.Data.Lookups;
using static App.Data.Others;
namespace App.Web;

public class SearchController : ControllerBase
{
    public void Imported(SqlConnection db)
    {
        string term = Request.Query["term"];
        Run(term, db);
    }

    public void Everywhere(SqlConnection db)
    {
        string term = Request.Query["term"];
        Fetch(term, db);
    }

    public void Silent(SqlConnection db)
    {
        string term = Request.Query["term"];
        Run("fixed", db);
        Look(term, db);
    }
}
