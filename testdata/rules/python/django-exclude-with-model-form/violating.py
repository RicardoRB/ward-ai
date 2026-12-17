from django import forms


class EntryForm(forms.ModelForm):
    class Meta:
        model = Entry
        exclude = ["secret"]


class OtherForm(ModelForm):
    class Meta:
        exclude = ()
