using System;

internal class StorageFailure : Exception { }

class ParseFailure : ApplicationException { }

public class Service
{
    private class Hidden : SystemException { }
}
