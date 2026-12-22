using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
using App.Data;
namespace App.Web;

public class SearchBase : ControllerBase
{
    protected ProductStore inherited;
}
