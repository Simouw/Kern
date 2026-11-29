import { render } from "solid-js/web";
import KernApp from "./kern/KernApp";
import "./styles.css";
import "./revamp.css";
import "./control.css";
import "./kern/kern.css";
import "./kern/hulyMotion.css";
import "./kern/hulyTheme.css";

render(() => <KernApp />, document.getElementById("root")!);
