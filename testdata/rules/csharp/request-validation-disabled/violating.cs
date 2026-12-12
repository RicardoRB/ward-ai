using System.Web.Mvc;

public class HomeController
{
    [ValidateInput(false)]
    public void Save()
    {
    }
}

[ValidateInput(false)]
public class OtherController
{
}
