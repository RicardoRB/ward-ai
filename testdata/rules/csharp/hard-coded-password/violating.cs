public class Settings
{
    private const string DatabasePassword = "s3cret-value";
    public string AdminPwd { get; set; } = "hunter2value";
    private string password = "changeit";

    public void Fill(Account account)
    {
        account.Password = "welcome1";
        var other = new Account { Password = "initial99" };
        var third = new Account() { Password = "initial99" };
        string userPassword = "abc12345";
    }
}

public class Account
{
    public string Password { get; set; }
}
