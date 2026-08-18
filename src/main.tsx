import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";
import { DockView } from "./DockView";
import "./styles.css";

// UX-R7: the Stream Dock is a standalone window (see tauri.conf.json's
// "dock" window, pointed at "index.html#/dock") rather than a second
// route inside the main app shell -- this hash check is the entire
// routing layer, no router library needed for two entry points.
const isDockWindow = window.location.hash.startsWith("#/dock");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>{isDockWindow ? <DockView /> : <App />}</React.StrictMode>
);
