import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { DetailsWindow } from "./features/details/DetailsWindow";
import { applyTheme, loadTheme } from "./features/theme/theme";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root element");

// Named in src-tauri/src/details/mod.rs.
const isDetails = isTauri() && getCurrentWindow().label.startsWith("details-");

// Before the first draw, so the window never flashes the wrong colors. macOS
// gives the deck's choice to the app's other windows by itself.
if (!isDetails) applyTheme(loadTheme());

createRoot(root).render(
  <StrictMode>{isDetails ? <DetailsWindow /> : <App />}</StrictMode>,
);
