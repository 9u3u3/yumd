// Keys: Ctrl+Q or Ctrl+W closes the window. Ctrl+R or F5 reloads the file.
// Alt+Left goes back. Alt+Right goes forward.
document.addEventListener("keydown", (e) => {
  const ctrl = e.ctrlKey || e.metaKey;
  const key = e.key.toLowerCase();
  if (ctrl && (key === "q" || key === "w")) {
    e.preventDefault();
    window.ipc.postMessage("quit");
  } else if ((ctrl && key === "r") || e.key === "F5") {
    e.preventDefault();
    location.reload();
  } else if (e.altKey && e.key === "ArrowLeft") {
    history.back();
  } else if (e.altKey && e.key === "ArrowRight") {
    history.forward();
  }
});
window.ipc.postMessage("title:" + document.title);
