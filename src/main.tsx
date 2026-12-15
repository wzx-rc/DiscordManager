import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/bricolage-grotesque/opsz.css";
import "@fontsource-variable/instrument-sans";
import "./styles/app.css";
import { App } from "./App";
import { DataProvider, createDataSource } from "./data";

const source = createDataSource();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <DataProvider source={source}>
      <App />
    </DataProvider>
  </StrictMode>,
);
