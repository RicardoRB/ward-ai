using System;
using System.Web.UI;

public class Checkout : Page
{
    protected override void OnInit(EventArgs e)
    {
        base.OnInit(e);
        ViewStateUserKey = Session.SessionID;
    }
}

public class Profile : Page
{
    protected void Page_Init(object sender, EventArgs e)
    {
        this.ViewStateUserKey = Session.SessionID;
    }
}

public abstract class SecuredPage : Page
{
}

public class Inherited : SecuredPage
{
}

public class NotAPage
{
    public string ViewStateUserKey { get; set; }
}

public class UnknownBase : Missing.BasePage
{
}
