import "./style.css";
import { start } from "./i18n.js";
import { mount } from "./player.js";
start();
window.demo = mount(document.getElementById("demo"), { full: true });
