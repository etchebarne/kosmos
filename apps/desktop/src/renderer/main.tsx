import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import { followAppearance } from "./lib/appearance.ts";
import "./index.css";

// Before the first render, so the first frame is already in the right theme.
followAppearance();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
