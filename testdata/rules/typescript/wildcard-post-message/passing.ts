export function send(frame: any, data: any) {
  frame.contentWindow.postMessage(data, 'https://widget.example.com');
}
// frame.contentWindow.postMessage(data, '*');
const quoted1032 = "frame.contentWindow.postMessage(data, '*');";
const templated1032 = `frame.contentWindow.postMessage(data, '*');`; // ward #1032
