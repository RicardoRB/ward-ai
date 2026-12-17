final class T extends Activity {
  @Override
  void onCreate(Bundle state) {
    AndroidInjection.inject(this);
    super.onCreate(state);
  }
  String wardText3 = "void onCreate(Bundle b) { super.onCreate(b); AndroidInjection.inject(this); }";
  // void onCreate(Bundle b) { super.onCreate(b); AndroidInjection.inject(this); }
}
