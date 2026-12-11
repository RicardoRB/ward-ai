using System.Data;
using System.Linq.Dynamic.Core;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public object Compute(DataTable table)
    {
        return table.Compute("SUM(price)", "");
    }

    public void Filter(DataView view)
    {
        var id = int.Parse(Request.Query["id"]);
        view.RowFilter = "id = " + id;
    }

    public string Show()
    {
        var formula = Request.Query["formula"];
        // table.Compute(formula, "")
        return "table.Compute(" + formula + ")";
    }
}
