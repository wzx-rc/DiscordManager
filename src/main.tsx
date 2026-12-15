import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource/michroma/latin-400.css";
import "@fontsource-variable/hanken-grotesk";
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
