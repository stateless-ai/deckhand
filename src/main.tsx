import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { applyTheme, loadTheme } from "./features/theme/theme";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root element");

// Before the first draw, so the window never flashes the wrong colors.
applyTheme(loadTheme());

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
