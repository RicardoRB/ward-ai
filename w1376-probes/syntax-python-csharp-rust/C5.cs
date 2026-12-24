class C5
{
#if NEVER
    void A() { }
#else
    [Obsolete]
#endif
    private void Open() { }
}
