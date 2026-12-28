import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { Inspector } from "#src/inspector/inspector";
import "./style.css";

const root = document.getElementById("root");
if (!root) throw new Error("the page has no root element");

createRoot(root).render(
  <StrictMode>
    <Inspector />
  </StrictMode>,
);
