using System.Windows.Markup;
using Microsoft.AspNetCore.Mvc;

public class ViewController : ControllerBase
{
    public object Render()
    {
        var markup = Request.Form["markup"];
        var length = markup.ToString().Length;
        return XamlReader.Parse("<Button xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" />");
    }
}
