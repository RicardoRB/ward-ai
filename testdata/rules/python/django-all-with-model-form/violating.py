from django import forms


class EntryForm(forms.ModelForm):
    class Meta:
        model = Entry
        fields = "__all__"


class OtherForm(ModelForm):
    class Meta:
        fields = '__all__'
