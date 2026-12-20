import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { PanelApp } from "@/app/panel-app";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("#root element missing from index.html");

createRoot(root).render(
  <StrictMode>
    <PanelApp />
  </StrictMode>,
);
