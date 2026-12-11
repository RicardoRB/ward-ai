try {
  run();
} catch (error) {
  report(error);
}
// } catch (error) {}
const quoted1032 = "} catch (error) {}";
const templated1032 = `} catch (error) {}`; // ward #1032
try {
  run();
} catch (error) {
  // the failure is expected and ignored
}
