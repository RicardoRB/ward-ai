// try { try { try {} } } in a comment
const note = "try { try { try {} } }";
function a() {
  try {
    try {
      run();
    } finally {
      stop();
    }
  } finally {
    stop();
  }
  try {
    run();
  } finally {
    stop();
  }
}
