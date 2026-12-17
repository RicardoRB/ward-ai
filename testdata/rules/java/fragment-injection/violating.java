class Settings extends PreferenceActivity {
    void show() {
    }
}

class Open extends PreferenceActivity {
    protected boolean isValidFragment(String name) {
        return true;
    }
}
