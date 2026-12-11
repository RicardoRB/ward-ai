try {
  load();
} catch (error) {
  log(error);
}
try {
  run();
} catch {
  retry();
}
try {
  run();
} catch (err) {
  console.log(`failed: ${err}`);
}
try {
  parse();
} catch (error) {
  // keep the thrown value as the cause
  throw new Wrapped(error);
}
try {
  save();
} catch (error) {
  if (!ignore) {
    // rethrow what the caller cannot ignore
    throw error;
  }
}
function keep() {
  try {
    run();
  } catch (error) {
    return error;
  }
}
try {
  run();
} catch (error) {
  if (typeof error === 'string') {
    retry();
  }
}
try {
  run();
} catch (error) {
  if (error instanceof TypeError) {
    retry();
  }
}
// } catch (error) {
const quoted1032 = "} catch (error) {";
const templated1032 = `} catch (error) {`; // ward #1032
