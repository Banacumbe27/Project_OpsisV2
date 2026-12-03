import { createApp } from "vue";
import App from "./App.vue";

document.addEventListener("contextmenu", (event) => event.preventDefault());

createApp(App).mount("#app");
