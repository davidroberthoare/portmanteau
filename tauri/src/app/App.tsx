import { Shell } from "../shell/Shell";
import { useSettings } from "../state/settings";

export function App() {
  // The texts are read while drawing: a new language starts the window afresh.
  const language = useSettings((s) => s.settings?.interface_language);
  return <Shell key={language ?? "loading"} />;
}
