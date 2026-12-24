import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { DetailsWindow } from "./features/details/DetailsWindow";
import { SettingsWindow } from "./features/settings/SettingsWindow";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root element");

/** The windows get their labels in Rust, in `details` and `settings`. */
function Page() {
  const label = isTauri() ? getCurrentWindow().label : "main";
  if (label === "settings") return <SettingsWindow />;
  if (label.startsWith("details-")) return <DetailsWindow />;
  return <App />;
}

createRoot(root).render(
  <StrictMode>
    <Page />
  </StrictMode>,
);
