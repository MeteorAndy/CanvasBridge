import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource/maple-mono/400.css";
import "@fontsource/maple-mono/500.css";
import "@fontsource/maple-mono/600.css";
import App from "./App";
import ImageSaveMenu from "./ImageSaveMenu";
import { initTheme } from "./theme";
import "./style.css";

// Apply the resolved theme synchronously, before first paint, so there is no
// flash of the wrong theme. Must run before createRoot().render().
initTheme();

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
    <ImageSaveMenu />
  </React.StrictMode>
);
