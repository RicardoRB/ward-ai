class Safe extends PreferenceActivity {
    protected boolean isValidFragment(String name) {
        return Known.class.getName().equals(name);
    }
}

// class Other extends PreferenceActivity {}
class Plain extends Activity {
    String text = "class Other extends PreferenceActivity {}";
}
