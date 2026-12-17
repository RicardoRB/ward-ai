using System.Windows.Markup;
using Microsoft.AspNetCore.Mvc;

public class ViewController : ControllerBase
{
    public object Render()
    {
        var markup = Request.Form["markup"];
        return XamlReader.Parse(markup);
    }
}
