import "./styles/app.css";

import { render } from "solid-js/web";

import { App, isOverlayWindow } from "./App";

function blockBrowserDefaults(): void {
  window.print = () => {};
  window.addEventListener(
    "keydown",
    (event) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") {
        event.preventDefault();
      }
    },
    true,
  );
  if (isOverlayWindow()) {
    window.addEventListener(
      "contextmenu",
      (event) => {
        event.preventDefault();
      },
      true,
    );
  }
}

blockBrowserDefaults();
const root = document.querySelector("#root");
if (root !== null) {
  render(() => <App />, root);
}
