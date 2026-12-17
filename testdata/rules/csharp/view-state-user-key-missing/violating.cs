using System;
using System.Web.UI;

public class Checkout : Page
{
    protected override void OnInit(EventArgs e)
    {
        base.OnInit(e);
    }

    protected void Page_Load(object sender, EventArgs e)
    {
        var key = "fixed";
    }
}

public class Profile : System.Web.UI.Page
{
}
