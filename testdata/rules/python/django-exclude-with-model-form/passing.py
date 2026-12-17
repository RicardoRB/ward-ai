from django import forms


class EntryForm(forms.ModelForm):
    class Meta:
        model = Entry
        fields = ["name"]


class PlainForm(forms.Form):
    class Meta:
        exclude = ["secret"]


class Helper(forms.ModelForm):
    note = "exclude = ['secret']"
    # exclude = ["secret"]

    class Meta:
        fields = ("name",)
