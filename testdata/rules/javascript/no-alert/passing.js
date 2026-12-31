const message = "hi";
console.log(message);
// const ok = alert("hi");
const quoted1032 = "const ok = alert(\"hi\");";
const templated1032 = `const ok = alert("hi");`; // ward #1032
function custom(alert) {
  alert();
}
const confirm = dialogs.confirm;
confirm();
