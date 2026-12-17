using System.Data;
using System.Linq.Dynamic.Core;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public object Compute(DataTable table)
    {
        var formula = Request.Query["formula"];
        return table.Compute(formula, "");
    }

    public void Filter(DataView view)
    {
        var filter = Request.Query["filter"];
        view.RowFilter = "name = '" + filter + "'";
    }

    public object Relay(DataTable table)
    {
        var formula = Request.Query["formula"];
        return Run(table, formula);
    }

    private object Run(DataTable table, string text)
    {
        return table.Compute(text, "");
    }
}
