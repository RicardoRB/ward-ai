using System.Web.Mvc;

public class HomeController
{
    [ValidateInput(true)]
    public void Save()
    {
    }

    [AllowHtml]
    public string Body { get; set; }

    // [ValidateInput(false)]
    private string text = "[ValidateInput(false)]";
}
