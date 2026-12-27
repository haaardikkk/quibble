import "@fontsource-variable/bricolage-grotesque";
import "@fontsource-variable/hanken-grotesk";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Bar } from "./Bar";
import { Ink } from "./Ink";
import { Region } from "./Region";
import "./styles.css";

const view = location.hash.slice(1) || "main";
document.documentElement.dataset.view = view;
createRoot(document.getElementById("root")!).render(view === "bar" ? <Bar /> : view === "region" ? <Region /> : view === "ink" ? <Ink /> : <App />);
