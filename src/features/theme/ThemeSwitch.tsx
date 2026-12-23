import { useState } from "react";
import { Segmented } from "../../components/Segmented";
import { applyTheme, loadTheme, saveTheme, type Theme } from "./theme";

const options = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
] as const;

export function ThemeSwitch() {
  const [theme, setTheme] = useState(loadTheme);

  function choose(next: Theme) {
    setTheme(next);
    applyTheme(next);
    saveTheme(next);
  }

  return (
    <Segmented
      legend="Appearance"
      options={options}
      value={theme}
      onChange={choose}
    />
  );
}
