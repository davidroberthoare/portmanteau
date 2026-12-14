// The browser entry: installs the web transport and dialogs, then starts the same app as the desktop.
import { useTransport } from "../api";
import { useDialogs } from "../api/dialogs";
import { webTransport } from "./client";
import { webDialogs } from "./dialogs";

useTransport(webTransport);
useDialogs(webDialogs);
void import("../main");
