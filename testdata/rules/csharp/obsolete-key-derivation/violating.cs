public class Keys
{
    public byte[] Derive(string secret, byte[] salt)
    {
        var bytes = new PasswordDeriveBytes(secret, salt);
        return bytes.GetBytes(16);
    }
}
