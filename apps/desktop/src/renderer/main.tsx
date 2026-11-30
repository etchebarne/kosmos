import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import { followSystemColorScheme } from "./lib/color-scheme.ts";
import "./index.css";

// Before the first render, so the first frame already has the right colors.
followSystemColorScheme();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
