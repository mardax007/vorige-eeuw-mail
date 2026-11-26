import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { showKeptLook } from "./ui/theme";

// Before the first screen is drawn, so a dark window does not open white.
showKeptLook();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
